#pragma once
#include "CoreMinimal.h"
#include "FFLibrary.h"

/// Friends through Steam. Steam carries what the game sends between two computers (ff_tunnel_* in
/// ff_game.h), and its friends list joins a world: the line that lets a friend in is told to Steam,
/// which offers "Join game" and "Invite to game" there.
///
/// Without Steam, or when it isn't running, all of this does nothing.
class FFFSteam
{
public:
	FFFSteam();
	~FFFSteam();

	/// `AppId` 0 leaves Steam alone. The library must be loaded.
	void Start(const FFFLibrary& Library, uint32 AppId);
	void Stop();

	/// Once a frame.
	void Advance();

	/// The line that lets a friend into the world we are in; empty when there is none.
	void Tell(const FString& Line);

	/// An invitation that was accepted, to be joined now; empty when there is none. Given once.
	FString Accepted();

private:
	struct FImpl;
	TUniquePtr<FImpl> Impl;
	/// From the command line or from Steam, until somebody asks for it.
	FString Waiting;
};
