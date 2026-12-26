#pragma once
#include "CoreMinimal.h"
#include "FFMenusLibrary.h"
#include "Styling/SlateBrush.h"
#include "UObject/StrongObjectPtr.h"
#include "Widgets/SLeafWidget.h"

class UTexture2D;

/// The whole window: passes in the mouse and the keys, and paints the triangles that come back.
/// It knows no screen and no layout.
class SFFMenus : public SLeafWidget
{
public:
	SLATE_BEGIN_ARGS(SFFMenus) {}
	SLATE_END_ARGS()

	void Construct(const FArguments& Arguments, TSharedRef<FFFMenusLibrary> InLibrary, FfmMenus* InMenus);
	virtual ~SFFMenus() override;

	FfmMenus* Menus() const { return Running; }
	bool IsOpen() const { return bOpen; }

	/// Something to build was chosen: its kind and its id.
	TFunction<void(const FString&, const FString&)> OnHold;
	/// A screen opened, or the last one closed.
	TFunction<void(bool)> OnOpen;
	/// What ffm_news says, as JSON.
	TFunction<void(const FString&)> OnNews;

	virtual void Tick(const FGeometry& Geometry, const double Now, const float DeltaTime) override;
	virtual int32 OnPaint(const FPaintArgs& Arguments, const FGeometry& Geometry, const FSlateRect& Cut,
		FSlateWindowElementList& Out, int32 Layer, const FWidgetStyle& Style, bool bEnabled) const override;
	virtual FVector2D ComputeDesiredSize(float Scale) const override { return FVector2D(1280.0, 720.0); }

	virtual bool SupportsKeyboardFocus() const override { return true; }
	virtual FReply OnMouseMove(const FGeometry& Geometry, const FPointerEvent& Event) override;
	virtual void OnMouseLeave(const FPointerEvent& Event) override;
	virtual FReply OnMouseButtonDown(const FGeometry& Geometry, const FPointerEvent& Event) override;
	virtual FReply OnMouseButtonDoubleClick(const FGeometry& Geometry, const FPointerEvent& Event) override;
	virtual FReply OnMouseButtonUp(const FGeometry& Geometry, const FPointerEvent& Event) override;
	virtual FReply OnMouseWheel(const FGeometry& Geometry, const FPointerEvent& Event) override;
	virtual FReply OnKeyDown(const FGeometry& Geometry, const FKeyEvent& Event) override;
	virtual FReply OnAnalogValueChanged(const FGeometry& Geometry, const FAnalogInputEvent& Event) override;
	virtual FReply OnKeyUp(const FGeometry& Geometry, const FKeyEvent& Event) override;
	virtual FReply OnKeyChar(const FGeometry& Geometry, const FCharacterEvent& Event) override;

private:
	struct FPicture
	{
		TStrongObjectPtr<UTexture2D> Texture;
		FSlateBrush Brush;
	};
	struct FPart
	{
		uint64 Texture;
		/// In pixels of the widget.
		FSlateRect Cut;
		/// Placed in pixels of the widget; OnPaint moves them to where the widget is.
		TArray<FSlateVertex> Vertices;
		TArray<SlateIndex> Indices;
	};

	void Take(const FfmPatch& Patch);
	void Mouse(const FGeometry& Geometry, const FPointerEvent& Event);
	FReply Key(const FKeyEvent& Event, bool bDown);
	/// A key or mouse button went down. True: the settings waited for it, and it is used up.
	bool Catch(const FKey& Key);
	/// The left stick of a controller, which moves the pointer while a page is open.
	FVector2f Stick = FVector2f::ZeroVector;
	/// The right stick, up and down: it scrolls, and on the map it zooms.
	float Scroll = 0.f;
	/// Sees every button before anybody, also while no page is open: what is in use decides what is written on keys.
	TSharedPtr<class IInputProcessor> Watch;

	/// Kept as long as `Running`, which lives in it.
	TSharedPtr<FFFMenusLibrary> Library;
	FfmMenus* Running = nullptr;
	bool bOpen = false;
	double Seconds = 0.0;
	TMap<uint64, TUniquePtr<FPicture>> Pictures;
	TArray<FPart> Parts;
};
