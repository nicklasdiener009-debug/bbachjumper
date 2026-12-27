#pragma once
#include "Async/Future.h"
#include "AudioMixerBlueprintLibrary.h"
#include "Components/SynthComponent.h"
#include "CoreMinimal.h"
#include "FFLibrary.h"
#include "GameFramework/Actor.h"
#include "FFSound.generated.h"

/// What the thread of the sound card needs. It outlives neither the library nor the game: `Close`
/// waits for the part that is being filled, and from then on there is silence.
class FFFSpeaker
{
public:
	FFFSpeaker(decltype(&::ff_speaker_fill) InFill, decltype(&::ff_speaker_close) InClose) : FillWith(InFill), CloseWith(InClose) {}
	~FFFSpeaker() { Close(); }

	void Open(FfSpeaker* New);
	void Close();
	/// Left and right in turn. Never waits.
	void Fill(float* Samples, int32 Count);

private:
	FCriticalSection Using;
	FfSpeaker* Speaker = nullptr;
	decltype(&::ff_speaker_fill) FillWith;
	decltype(&::ff_speaker_close) CloseWith;
};

/// The names of the microphones and of the speakers that are there.
DECLARE_MULTICAST_DELEGATE_TwoParams(FFFOnSoundDevices, const TArray<FString>&, const TArray<FString>&);

UCLASS()
class UFFSpeaker : public USynthComponent
{
	GENERATED_BODY()

public:
	TSharedPtr<FFFSpeaker> Speaker;

protected:
	virtual bool Init(int32& SampleRate) override;
	virtual int32 OnGenerateAudio(float* Out, int32 Count) override;
};

/// Everything that is heard. What sounds when, where and how loud is decided in crates/sound.
///
/// Silent in runs without a person (-unattended) and with -nosound; -FFSound makes the first ones
/// heard too. `ff.Volume 0.5` or `ff.VolumeMachines 0.5` on the console, or the settings page.
UCLASS()
class FFSOUND_API AFFSound : public AActor
{
	GENERATED_BODY()

public:
	AFFSound();
	virtual void BeginPlay() override;
	virtual void EndPlay(const EEndPlayReason::Type Why) override;

	/// Null when this world has none.
	static AFFSound* Of(const UWorld* World);

	/// Something that only Unreal knows of, such as "menu_open" or "swing_sword"; the names stand in
	/// crates/sound/data/sounds.json. Without a place it comes from the player.
	void Play(const ANSICHAR* Name, float Strength = 1.f);
	void PlayAt(const ANSICHAR* Name, const FVector& At, float Strength = 1.f);

	/// The key to talk went down or up. Nothing leaves this computer while it is up.
	void Talk(bool bNow);

	/// Looks what microphones and speakers there are and tells it with `OnDevices`, a moment later.
	void ListDevices();
	FFFOnSoundDevices OnDevices;

	/// 0 to 1 each. Below 0: as the sky of the world has it.
	float Wind = -1.f;
	float Night = -1.f;
	float Rain = -1.f;
	/// 0 to 1 each.
	float People = 1.f;
	float Factory = 1.f;
	float Around = 1.f;
	float Menus = 1.f;

private:
	struct FMade
	{
		FfSound* Sound = nullptr;
		FfSpeaker* Speaker = nullptr;
	};

	void OnFrame(const FfFrame& Frame);
	void Speak(FfClient* Client);
	/// Carries out ff.Speaker and tells the devices to whoever asked.
	void Devices();
	UFUNCTION() void OnOutputs(const TArray<FAudioOutputDeviceInfo>& There);

	UPROPERTY() TObjectPtr<UFFSpeaker> Card;
	TSharedPtr<FFFSpeaker> Speaker;
	/// All sounds are made beside the loading of the game, which takes about a second.
	TFuture<FMade> Making;
	FfSound* Sound = nullptr;
	const FFFLibrary* Library = nullptr;
	FDelegateHandle Listening;
	double Before = 0.0;
	/// Made when somebody first talks.
	TSharedPtr<class FFFMicrophone> Microphone;
	TArray<float> Said;
	/// The microphones, while they are being looked up.
	TFuture<TArray<FString>> Listing;
	/// What `ListDevices` found and has not told yet.
	TArray<FString> Microphones;
	TArray<FString> Speakers;
	bool bToTell = false;
	bool bAskingOutputs = false;
	/// The speakers that the sound goes to, by ff.Speaker. Empty: nobody has chosen.
	FString Speaking;
	bool bTalks = false;
	bool bSpoke = false;
	bool bWarned = false;
	double TalksUntil = 0.0;
};
