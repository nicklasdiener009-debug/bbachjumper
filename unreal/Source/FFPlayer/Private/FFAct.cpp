#include "FFAct.h"

#include "Dom/JsonObject.h"
#include "FFPlayerController.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
	uint32 Key(const FString& Name)
	{
		static const TMap<FString, uint32> Keys = {
			{TEXT("place"), FF_KEY_PLACE}, {TEXT("remove"), FF_KEY_REMOVE}, {TEXT("many"), FF_KEY_MANY},
			{TEXT("turn"), FF_KEY_TURN}, {TEXT("turn_back"), FF_KEY_TURN_BACK}, {TEXT("grid"), FF_KEY_GRID},
			{TEXT("back"), FF_KEY_BACK}, {TEXT("keep"), FF_KEY_KEEP}, {TEXT("same"), FF_KEY_SAME}, {TEXT("use"), FF_KEY_USE},
			{TEXT("copy"), FF_KEY_COPY}, {TEXT("undo"), FF_KEY_UNDO}, {TEXT("redo"), FF_KEY_REDO},
		};
		const uint32* Found = Keys.Find(Name);
		if (!Found && !Name.IsEmpty())
		{
			UE_LOG(LogTemp, Error, TEXT("act.json: there is no key %s"), *Name);
		}
		return Found ? *Found : 0;
	}
}

bool FFFAct::Load()
{
	FString Path = FPaths::ProjectDir() / TEXT("Data/act.json");
	FParse::Value(FCommandLine::Get(), TEXT("FFAct="), Path);
	FString Text;
	TSharedPtr<FJsonObject> File;
	const TArray<TSharedPtr<FJsonValue>>* All = nullptr;
	if (!FFileHelper::LoadFileToString(Text, *Path)
		|| !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), File) || !File
		|| !File->TryGetNumberField(TEXT("seconds"), Seconds) || !File->TryGetArrayField(TEXT("do"), All))
	{
		return false;
	}
	for (const TSharedPtr<FJsonValue>& Value : *All)
	{
		const TSharedPtr<FJsonObject> From = Value->AsObject();
		if (!From)
		{
			return false;
		}
		FDeed& Deed = Deeds.Emplace_GetRef();
		FString Press, Hold, Blow;
		// What is left out keeps its value.
		From->TryGetNumberField(TEXT("at"), Deed.At);
		From->TryGetNumberField(TEXT("for"), Deed.For);
		From->TryGetNumberField(TEXT("right"), Deed.Right);
		From->TryGetNumberField(TEXT("forward"), Deed.Forward);
		From->TryGetNumberField(TEXT("turn"), Deed.TurnRight);
		From->TryGetNumberField(TEXT("up"), Deed.TurnUp);
		From->TryGetBoolField(TEXT("jump"), Deed.bJump);
		From->TryGetBoolField(TEXT("sprint"), Deed.bSprint);
		From->TryGetBoolField(TEXT("crouch"), Deed.bCrouch);
		From->TryGetStringField(TEXT("press"), Press);
		From->TryGetStringField(TEXT("hold"), Hold);
		From->TryGetStringField(TEXT("blow"), Blow);
		From->TryGetBoolField(TEXT("weapon"), Deed.bWeapon);
		From->TryGetBoolField(TEXT("face"), Deed.bFace);
		From->TryGetBoolField(TEXT("to_tree"), Deed.bToTree);
		if (const TArray<TSharedPtr<FJsonValue>>* To = nullptr; From->TryGetArrayField(TEXT("to"), To) && To->Num() == 2)
		{
			Deed.To = FVector2D((*To)[0]->AsNumber(), (*To)[1]->AsNumber());
		}
		From->TryGetBoolField(TEXT("to_beast"), Deed.bToBeast);
		if (FString Screen; From->TryGetStringField(TEXT("screen"), Screen))
		{
			Deed.Screen = Screen;
		}
		if (int32 Slot = 0; From->TryGetNumberField(TEXT("slot"), Slot))
		{
			Deed.Slot = Slot - 1;
		}
		Deed.Press = Key(Press);
		Deed.Hold = Key(Hold);
		Deed.bThrust = Blow == TEXT("thrust");
		Deed.Blows = Deed.bThrust || Blow == TEXT("strike") ? FF_STRIKE : Blow == TEXT("guard") ? FF_GUARD
			: Blow == TEXT("aside") ? FF_STEP_ASIDE : 0;
		if (!Deed.Blows && !Blow.IsEmpty())
		{
			UE_LOG(LogTemp, Error, TEXT("act.json: there is no blow %s"), *Blow);
		}
	}
	return true;
}

FFFWish FFFAct::Between(double From, double To) const
{
	FFFWish Wish;
	for (const FDeed& Deed : Deeds)
	{
		const bool bBegins = Deed.At >= From && Deed.At < To;
		if (bBegins)
		{
			Wish.Fingers.Pressed |= Deed.Press;
			Wish.Fingers.Held |= Deed.Press;
			Wish.bWeapon |= Deed.bWeapon;
			Wish.Fingers.Slot = Deed.Slot != INDEX_NONE ? Deed.Slot : Wish.Fingers.Slot;
		}
		if (!bBegins && (To <= Deed.At || From >= Deed.At + Deed.For))
		{
			continue;
		}
		Wish.Fingers.Held |= Deed.Hold;
		Wish.Blows |= Deed.Blows;
		Wish.Thrust |= int32(Deed.bThrust);
		Wish.Right += Deed.Right;
		Wish.Forward += Deed.Forward;
		Wish.bJump |= Deed.bJump;
		Wish.bSprint |= Deed.bSprint;
		Wish.bCrouch |= Deed.bCrouch;
		// Soft at both ends, and in the end exactly the whole turn.
		const auto Done = [&Deed](double Time)
		{
			return Deed.For > 0.0 ? FMath::SmoothStep(0.0, 1.0, (Time - Deed.At) / Deed.For) : double(Time > Deed.At);
		};
		const double Part = Done(To) - Done(From);
		Wish.TurnRight += Deed.TurnRight * Part;
		Wish.TurnUp += Deed.TurnUp * Part;
	}
	return Wish;
}

bool FFFAct::Faces(double Time) const
{
	return Deeds.ContainsByPredicate([Time](const FDeed& D) { return D.bFace && Time >= D.At && Time < D.At + D.For; });
}

bool FFFAct::ToTree(double Time) const
{
	return Deeds.ContainsByPredicate([Time](const FDeed& D) { return D.bToTree && Time >= D.At && Time < D.At + D.For; });
}

const FVector2D* FFFAct::WalkTo(double Time) const
{
	const FDeed* Deed = Deeds.FindByPredicate([Time](const FDeed& D) { return D.To && Time >= D.At && Time < D.At + D.For; });
	return Deed ? &*Deed->To : nullptr;
}

bool FFFAct::ToBeast(double Time) const
{
	return Deeds.ContainsByPredicate([Time](const FDeed& D) { return D.bToBeast && Time >= D.At && Time < D.At + D.For; });
}

const FString* FFFAct::Screen(double From, double To) const
{
	const FDeed* Deed = Deeds.FindByPredicate([From, To](const FDeed& D) { return D.Screen && D.At >= From && D.At < To; });
	return Deed ? &*Deed->Screen : nullptr;
}
