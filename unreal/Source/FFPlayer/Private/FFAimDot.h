#pragma once
#include "CoreMinimal.h"
#include "Rendering/DrawElements.h"
#include "Styling/CoreStyle.h"
#include "Widgets/SLeafWidget.h"

/// A small mark over the picture, for third person: where what the eyes aim at is seen.
class SFFAimDot : public SLeafWidget
{
public:
	SLATE_BEGIN_ARGS(SFFAimDot) {}
	SLATE_END_ARGS()

	void Construct(const FArguments&) { SetVisibility(EVisibility::HitTestInvisible); }

	/// In pixels of the picture, or nowhere.
	void Show(TOptional<FVector2D> NewOn)
	{
		On = NewOn;
		Invalidate(EInvalidateWidgetReason::Paint);
	}

	virtual FVector2D ComputeDesiredSize(float) const override { return FVector2D::ZeroVector; }

	virtual int32 OnPaint(const FPaintArgs& Args, const FGeometry& Area, const FSlateRect& Culling, FSlateWindowElementList& Out,
		int32 Layer, const FWidgetStyle& Style, bool bEnabled) const override
	{
		if (!On)
		{
			return Layer;
		}
		const FVector2D Middle = *On / FMath::Max(Area.Scale, 0.01f);
		const FSlateBrush* White = FCoreStyle::Get().GetBrush("WhiteBrush");
		// A light point with a dark edge, seen on snow and in a cave.
		const auto Square = [&](double Side, const FLinearColor& Colour, int32 On_)
		{
			const FVector2D Size(Side, Side);
			FSlateDrawElement::MakeBox(Out, On_, Area.ToPaintGeometry(FVector2f(Size), FSlateLayoutTransform(FVector2f(Middle - Size / 2.0))),
				White, ESlateDrawEffect::None, Colour);
		};
		Square(6.0, FLinearColor(0.f, 0.f, 0.f, 0.6f), Layer);
		Square(3.0, FLinearColor(1.f, 0.96f, 0.88f, 0.9f), Layer + 1);
		return Layer + 1;
	}

private:
	TOptional<FVector2D> On;
};
