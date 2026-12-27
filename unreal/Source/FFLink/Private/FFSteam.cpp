#include "FFSteam.h"

#include "FFLinkSubsystem.h"
#include "HAL/PlatformMisc.h"
#include "HAL/PlatformProcess.h"
#include "HAL/Runnable.h"
#include "HAL/RunnableThread.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include <atomic>

#if FF_STEAM
THIRD_PARTY_INCLUDES_START
#include "steam/steam_api.h"
#include "steam/isteamnetworkingmessages.h"
THIRD_PARTY_INCLUDES_END
#endif

namespace
{
	/// What starts the line in Steam's "connect", and so on the command line of a game that Steam starts for a friend.
	const TCHAR* JoinWord = TEXT("+ff_join ");

	/// Only the way through Steam of an invitation, or nothing. What comes from Steam or a command line must not
	/// send the game to an address of somebody's choosing.
	FString ThroughSteam(const FString& Line)
	{
		FString Places, Rest;
		if (Line.Split(TEXT("#"), &Places, &Rest))
		{
			TArray<FString> All;
			Places.ParseIntoArray(All, TEXT(","));
			for (const FString& Place : All)
			{
				if (Place.StartsWith(TEXT("steam-")))
				{
					return Place + TEXT("#") + Rest;
				}
			}
		}
		return FString();
	}

	FString InvitationIn(const FString& Text)
	{
		const int32 At = Text.Find(JoinWord);
		if (At == INDEX_NONE)
		{
			return FString();
		}
		FString Line = Text.Mid(At + FCString::Strlen(JoinWord)).TrimStart();
		int32 End = INDEX_NONE;
		if (Line.FindChar(TEXT(' '), End))
		{
			Line.LeftInline(End);
		}
		return ThroughSteam(Line.TrimQuotes());
	}
}

#if FF_STEAM

/// Carries in a thread of its own: a level that is loading must not let the line go silent.
struct FFFSteam::FImpl : FRunnable
{
	const FFFLibrary& Lib;
	FRunnableThread* Thread = nullptr;
	std::atomic<bool> bStop{false};
	FString Told;
	FString Asked;

	explicit FImpl(const FFFLibrary& Library) : Lib(Library) {}

	virtual uint32 Run() override
	{
		uint8 Datagram[2048];
		while (!bStop)
		{
			SteamNetworkingMessage_t* Messages[32];
			int32 Count = 0;
			while ((Count = SteamNetworkingMessages()->ReceiveMessagesOnChannel(0, Messages, UE_ARRAY_COUNT(Messages))) > 0)
			{
				for (int32 I = 0; I < Count; ++I)
				{
					const uint64 Friend = Messages[I]->m_identityPeer.GetSteamID64();
					Lib.tunnel_arrived(Friend, static_cast<const uint8*>(Messages[I]->GetData()), size_t(Messages[I]->GetSize()));
					Messages[I]->Release();
				}
			}
			uint64 Friend = 0;
			while (const size_t Size = Lib.tunnel_take(&Friend, Datagram, sizeof(Datagram)))
			{
				SteamNetworkingIdentity To;
				To.SetSteamID64(Friend);
				SteamNetworkingMessages()->SendMessageToUser(To, Datagram, uint32(Size),
					k_nSteamNetworkingSend_UnreliableNoNagle | k_nSteamNetworkingSend_AutoRestartBrokenSession, 0);
			}
			FPlatformProcess::Sleep(0.002f);
		}
		return 0;
	}

	/// Only friends on Steam may reach this computer. The join code still says who gets into a team.
	STEAM_CALLBACK(FImpl, OnSession, SteamNetworkingMessagesSessionRequest_t);
	/// "Join game" in the friends list, or an invitation that was accepted, while the game runs.
	STEAM_CALLBACK(FImpl, OnJoin, GameRichPresenceJoinRequested_t);
};

void FFFSteam::FImpl::OnSession(SteamNetworkingMessagesSessionRequest_t* Request)
{
	const CSteamID Who = Request->m_identityRemote.GetSteamID();
	if (SteamFriends()->GetFriendRelationship(Who) == k_EFriendRelationshipFriend)
	{
		SteamNetworkingMessages()->AcceptSessionWithUser(Request->m_identityRemote);
	}
}

void FFFSteam::FImpl::OnJoin(GameRichPresenceJoinRequested_t* Request)
{
	Asked = InvitationIn(UTF8_TO_TCHAR(Request->m_rgchConnect));
}

#else

struct FFFSteam::FImpl
{
};

#endif

FFFSteam::FFFSteam() = default;

FFFSteam::~FFFSteam()
{
	Stop();
}

void FFFSteam::Start(const FFFLibrary& Library, uint32 AppId)
{
	Waiting = InvitationIn(FCommandLine::Get());
#if FF_STEAM
	if (Impl || AppId == 0)
	{
		return;
	}
#if PLATFORM_WINDOWS
	// Loaded only here, so a computer where it is missing still starts the game.
	const FString Dll = FPaths::EngineDir() / TEXT("Binaries/ThirdParty/Steamworks") / STEAM_SDK_VER_PATH / TEXT("Win64/steam_api64.dll");
	if (!FPlatformProcess::GetDllHandle(*Dll))
	{
		UE_LOG(LogFFLink, Warning, TEXT("No Steam: %s is missing."), *Dll);
		return;
	}
#endif
	// Steam says which game it started. A game that was started by itself has to say it.
	if (FPlatformMisc::GetEnvironmentVariable(TEXT("SteamAppId")).IsEmpty())
	{
		const FString Id = FString::FromInt(AppId);
		FPlatformMisc::SetEnvironmentVar(TEXT("SteamAppId"), *Id);
		FPlatformMisc::SetEnvironmentVar(TEXT("SteamGameId"), *Id);
		FFileHelper::SaveStringToFile(Id, *(FString(FPlatformProcess::BaseDir()) / TEXT("steam_appid.txt")));
	}
	if (!SteamAPI_Init())
	{
		UE_LOG(LogFFLink, Display, TEXT("No Steam: it isn't running, or not signed in."));
		return;
	}
	Library.tunnel_open(SteamUser()->GetSteamID().ConvertToUint64());
	SteamNetworkingUtils()->InitRelayNetworkAccess();
	Impl = MakeUnique<FImpl>(Library);
	Impl->Thread = FRunnableThread::Create(Impl.Get(), TEXT("FFSteam"));
	UE_LOG(LogFFLink, Display, TEXT("Steam is there: friends can join from the friends list."));
#endif
}

void FFFSteam::Stop()
{
#if FF_STEAM
	if (!Impl)
	{
		return;
	}
	Impl->bStop = true;
	if (Impl->Thread)
	{
		Impl->Thread->WaitForCompletion();
		delete Impl->Thread;
	}
	Impl->Lib.tunnel_open(0);
	SteamFriends()->ClearRichPresence();
	Impl.Reset();
	SteamAPI_Shutdown();
#endif
}

void FFFSteam::Advance()
{
#if FF_STEAM
	if (Impl)
	{
		SteamAPI_RunCallbacks();
		if (!Impl->Asked.IsEmpty())
		{
			Waiting = MoveTemp(Impl->Asked);
			Impl->Asked.Empty();
		}
	}
#endif
}

void FFFSteam::Tell(const FString& Line)
{
#if FF_STEAM
	if (!Impl || Line == Impl->Told)
	{
		return;
	}
	Impl->Told = Line;
	if (Line.IsEmpty())
	{
		SteamFriends()->ClearRichPresence();
		return;
	}
	// Steam takes few letters, and a friend on Steam needs only the way through Steam.
	const FString Short = ThroughSteam(Line);
	if (Short.IsEmpty())
	{
		SteamFriends()->ClearRichPresence();
		return;
	}
	SteamFriends()->SetRichPresence("connect", TCHAR_TO_UTF8(*(JoinWord + Short)));
#endif
}

FString FFFSteam::Accepted()
{
	FString Line = MoveTemp(Waiting);
	Waiting.Empty();
	return Line;
}
