#pragma once
#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "FFGrowth.h"
#include "FFTileShape.h"
#include "HAL/IConsoleManager.h"
#include "FFFelled.h"
#include "FFFire.h"
#include "FFRocks.h"
#include "FFLand.generated.h"

struct FfFrame;
struct FfCatalogue;
struct FfOre;
class UFFLandLooks;
class UFFLinkSubsystem;
class UMaterialParameterCollection;
class UInstancedStaticMeshComponent;
class UMaterialInterface;
class UMaterialInstanceDynamic;
class UTexture2D;
class UStaticMeshComponent;

/// Draws the land of the running game around the eyes: ground and water tile by tile, near ones
/// exactly as a body walks on them, and every tree and rock. All of that comes from the simulation
/// (ff_land and ff_tile), so what is seen is what stops a body. Near the eyes grows what nobody
/// bumps into, by the rules in FFGrowth.h.
UCLASS()
class FFWORLD_API AFFLand : public AActor
{
	GENERATED_BODY()

public:
	AFFLand();
	virtual void BeginPlay() override;
	virtual void EndPlay(const EEndPlayReason::Type Reason) override;
	virtual void Tick(float Seconds) override;

private:
	/// Passes the season on to the land's materials, see Make/brook.py.
	void TellSeason(float Seconds);
	/// How thick the crowns of trees stand around and above the eyes, 0 to 1. valley.py has the same.
	float LeavesOver(const FVector& Eyes);

	UPROPERTY()
	TObjectPtr<UMaterialParameterCollection> Year;

	/// How high the water stands over the map's, in cm: rivers run high after rain and low in a dry summer (ff_weather).
	/// Only for the eye.
	double Rise = 0.0;

	/// What carts have worn (ff_tracks): how deep, from above 0 to 1, by the square of TrackWide it lies in. Asked anew
	/// every TrackEvery seconds.
	TMap<FIntPoint, float> Tracks;
	float TracksIn = 0.f;
	void ReadTracks(float Seconds);

	/// How far the gusts have come, in metres north and east.
	FVector2D Gusts = FVector2D::ZeroVector;

	struct FTile
	{
		int32 Step = 0;
		TWeakObjectPtr<UStaticMeshComponent> Ground, Water;
	};
	struct FRaw
	{
		TArray<float> Heights, Water;
		TArray<uint8> Kinds;
		/// Trees that shed, in metres from the tile's own corner.
		TArray<FFCover::Tree> Trees;
		/// Bushes that players pick: which plant of FFGrowth.h, metres from the tile's own corner, the turn from 0 to 1,
		/// the size, and the foot in cm on the map, x and z.
		struct FBush
		{
			int32 Plant;
			float North, East, Turn, Size;
			FIntPoint Foot;
		};
		TArray<FBush> Bushes;
	};
	/// A tile with what its neighbours add: enough to say what lies and grows on it.
	struct FWhole
	{
		TArray<float> Heights, Levels;
		TArray<uint8> Kinds;
		TArray<FFOre::Lode> Lodes;
		std::vector<FFCover::Point> Cover;
		FFCover::Tile Table{};
	};

	bool Find();
	void Plan(FIntPoint Middle);
	void Draw(FIntPoint At, int32 Step);
	/// Works on the land beyond the tiles, one tile's worth. False when it stands to the end of the map.
	bool DrawFar();
	/// Hides a square of the far land where all its tiles stand, and shows it where one is missing. By any of its tiles.
	void ShowFar(FIntPoint Tile);
	void Forget(FIntPoint At);
	/// What ff_tile says, kept for a while: every tile also needs the heights next to it.
	const FRaw* Read(FIntPoint At);
	/// The tile and all that lies on it, or nothing outside the map. `Every`: see FFCover::Of.
	TSharedPtr<FWhole> Whole(FIntPoint At, int32 Every = 1);
	/// Lets one more square of plants grow, or takes one away. False when all is as it should be.
	bool Grow(const FVector& Eyes);
	UStaticMeshComponent* Build(const FFTileShape::Shape& Shape, FIntPoint At, UMaterialInterface* Material, const TCHAR* Slot);
	/// Collects trees and rocks from some more tiles, or puts up the nearest group of them that is at most so
	/// many cm away. False when there is none left.
	bool Plant(const FVector& Eyes, double Within);
	/// Keeps in mind where something is built: nothing grows through a floor.
	void OnFrame(const FfFrame& Frame);
	/// Lays water into the halls of an expedition that flood now, as high as it stands there.
	void ShowFloods();
	/// Takes down all land, to be laid anew.
	void Clear();
	/// The plants there are out of date: something was just built or taken down. New ones take their place at once.
	void Regrow(const FBox2D& Floor);
	/// The land that one of the squares of Grown covers, in cm.
	FBox2D GrownOn(const FIntVector& At) const;
	/// How trodden the ground is there: 1 where something is built, less beside it, 0 from FeetWide on at the latest.
	float Trodden(const FVector& Foot) const;
	/// Tells the ground around the eyes how trodden it is, when something was built or the eyes have gone far enough.
	void PaintTrodden(const FVector& Eyes, float Seconds);
	/// Lays the grass flat where something is about to be built, so that one sees where it will stand.
	void LayDown(float Seconds);
	/// What the settings in ff.Land leave away, and the water they choose, applied to all that stands.
	void Spare();
	UMaterialInterface* WaterLook() const;
	/// How far the plants of a band are put up, in metres.
	double ReachOf(int32 Band) const;
	void AddOre(const FfCatalogue& All, const FfOre& Ore);
	/// The rocks of lodes that the team has found since.
	void ShowLodes(const FfCatalogue& All);
	/// Collects the ledges of some more ore places. False when there are none left.
	bool Mine();
	/// Metres up, on the two flat triangles of a square; the place in metres from the south-west corner of the map.
	TOptional<float> HeightAt(double North, double East);

	UPROPERTY()
	TObjectPtr<UFFLandLooks> Looks;
	/// The ground's material, and the picture in it of how trodden it is around the eyes. The picture lies on the whole
	/// world again and again; the material looks at it only near the eyes.
	UPROPERTY()
	TObjectPtr<UMaterialInstanceDynamic> Soil;
	UPROPERTY()
	TObjectPtr<UTexture2D> Feet;
	/// Where the eyes were when it was painted, whether something was built since, and the seconds until it may be painted anew.
	FVector2D FeetAt = FVector2D(MAX_dbl, MAX_dbl);
	bool FeetOld = true;
	float FeetIn = 0.f;
	/// The picture as far as it is painted, empty when none is begun, and what still belongs into it.
	TArray<uint8> FeetNew;
	TArray<uint32> FeetTodo;
	/// Where the grass lies flat, in cm; whether it does; and for how many more seconds.
	FBox2D SiteAt = FBox2D(FVector2D::ZeroVector, FVector2D::ZeroVector);
	bool SiteLies = false;
	float SiteIn = 0.f;

	UFFLinkSubsystem* Link = nullptr;
	/// Tiles along a side, and the south-west corner in cm.
	int32 Tiles = 0;
	/// FfFrame.land of what is laid: another number is other land, after a crossing.
	uint32 Stood = 0;
	double Corner = 0.0;
	TMap<FIntPoint, FTile> Drawn;
	/// The land beyond, by the square, see FFTileShape::Block; the squares still to be made; and what the last of them has so far.
	TMap<FIntPoint, FTile> Distant;
	TArray<FIntPoint> DistantTodo;
	FFTileShape::Shape DistantGround, DistantWater;
	int32 DistantTiles = 0;
	/// The water in the halls that flood, in the order of ff_floods.
	TArray<TWeakObjectPtr<UStaticMeshComponent>> Floods;
	TMap<FIntPoint, FRaw> Known;
	/// Whole tiles near by, for what grows there.
	TMap<FIntPoint, TSharedPtr<FWhole>> Near;
	/// What has grown, by the square; the third number is the band.
	TMap<FIntVector, TArray<TWeakObjectPtr<UInstancedStaticMeshComponent>>> Grown;
	/// Those of them where grass burnt or came back, or something was built or taken down, since they were put up.
	TSet<FIntVector> Stale;
	/// Shares of the regions, see FFCover::RegionMap.
	TArray<uint8> Regions;
	FFCover::RegionMap Where;
	/// The nearest is last.
	TArray<TPair<FIntPoint, int32>> Todo;
	/// Seconds until the leaves above the eyes are looked at again.
	float LeavesIn = 0.f;
	FVector LeavesAt = FVector::ZeroVector;
	FIntPoint Around = FIntPoint(MIN_int32, MIN_int32);

	struct FGroup
	{
		TArray<FTransform> Places;
		TArray<FVector3f> Tints;
	};
	/// By the sort, which of its shapes, and the square of land.
	using FGroupKey = TTuple<int32, int32, FIntPoint>;
	TMap<FGroupKey, FGroup> Groups;
	/// Those still to be put up, the nearest last; sorted anew when the eyes are in another square.
	TArray<FGroupKey> Order;
	FIntPoint OrderedFor = FIntPoint(MIN_int32, MIN_int32);
	TArray<FName> Sorts;
	/// For each of them the plant of FFGrowth.h if it is a bush that players pick, else -1; and whether there are any.
	TArray<int32> Bushes;
	bool HasBushes = false;
	int32 NextTile = 0, NextOre = 0;
	/// Those of them that players have taken down.
	FFFFelled Felled;
	FFFRocks Rocks;
	FFFFire Fire;
	/// A place with something to dig or gather: metres from the south-west corner of the map.
	struct FOre
	{
		double North, East;
		const FFOre::Look* Look;
		uint32 Number, Purity;
	};
	TArray<FOre> Ores;
	/// The lodes among them, which the team found while playing.
	TSet<uint32> Lodes;
	/// Until everything near the eyes is there for the first time.
	bool Opening = true;

	/// The floor of something built, in cm, and how high it lies.
	struct FFloor
	{
		FBox2D Area;
		double Low;
		/// Only belts and other lines: the way they take. Then `Area` is what holds all of it.
		TArray<FVector> Way;
		/// Beneath it 1, beside it less, where the ground is as high as `Foot`.
		float Trodden(const FVector& Foot) const;
	};
	TMap<uint32, FFloor> Floors;
	/// What stands in each square of FloorSquare cm.
	TMap<FIntPoint, TArray<uint32>> FloorsIn;
	/// The roofs and floors of what stands on the map from the start (.ffblocks), where nothing grows either.
	void AddMapFloors();
	FDelegateHandle Listening;
	FConsoleVariableSinkHandle Settings;
};
