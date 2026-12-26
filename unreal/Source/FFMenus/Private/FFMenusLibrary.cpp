#include "FFMenusLibrary.h"

#include "HAL/PlatformProcess.h"
#include "Misc/Paths.h"

DEFINE_LOG_CATEGORY(LogFFMenus);

// Never freed, not even when it doesn't fit: it is the same library that FFLink plays with, and on Windows one
// free here took it away under the running game, which then crashed as it closed.
FFFMenusLibrary::~FFFMenusLibrary() = default;

FString FFFMenusLibrary::Load()
{
#if PLATFORM_WINDOWS
	const TCHAR* File = TEXT("Win64/ff_game.dll");
#elif PLATFORM_MAC
	const TCHAR* File = TEXT("Mac/libff_game.dylib");
#else
	const TCHAR* File = TEXT("Linux/libff_game.so");
#endif
	const FString Path = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / TEXT("Library") / File);
	if (!FPaths::FileExists(Path))
	{
		return FString::Printf(TEXT("The game's library is missing: %s"), *Path);
	}
	void* Opened = FPlatformProcess::GetDllHandle(*Path);
	if (!Opened)
	{
		return FString::Printf(TEXT("The game's library doesn't open: %s"), *Path);
	}

	FString Wrong;
#define FFM_FETCH(Name) \
	Name = reinterpret_cast<decltype(Name)>(FPlatformProcess::GetDllExport(Opened, TEXT("ffm_" #Name))); \
	if (!Name) { Wrong += TEXT(" ffm_" #Name); }
	FFM_FUNCTIONS(FFM_FETCH)
#undef FFM_FETCH
	if (!Wrong.IsEmpty())
	{
		Wrong = TEXT("it lacks") + Wrong;
	}
	else if (version() != FFM_VERSION)
	{
		Wrong = FString::Printf(TEXT("it has version %u and this game needs %u"), version(), uint32(FFM_VERSION));
	}
	if (!Wrong.IsEmpty())
	{
		return TEXT("The game's library doesn't fit the menus: ") + Wrong;
	}
	Handle = Opened;
	return FString();
}
