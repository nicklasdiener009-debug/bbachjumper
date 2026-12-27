#include "SFFMenus.h"

#include "Engine/Texture2D.h"
#include "Framework/Application/IInputProcessor.h"
#include "Framework/Application/SlateApplication.h"
#include "InputCoreTypes.h"
#include "Rendering/DrawElements.h"
#include "Rendering/SlateRenderer.h"
#include "TextureResource.h"

namespace
{
	uint32 ButtonOf(const FKey& Key)
	{
		return Key == EKeys::RightMouseButton ? FFM_RIGHT : Key == EKeys::MiddleMouseButton ? FFM_MIDDLE : FFM_LEFT;
	}

	/// 0 for a key that the menus don't know.
	uint32 KeyOf(const FKeyEvent& Event)
	{
		static const TMap<FKey, uint32> Named = {
			{EKeys::Enter, FFM_ENTER}, {EKeys::Escape, FFM_ESCAPE}, {EKeys::Tab, FFM_TAB},
			{EKeys::BackSpace, FFM_BACKSPACE}, {EKeys::Delete, FFM_DELETE},
			{EKeys::Left, FFM_ARROW_LEFT}, {EKeys::Right, FFM_ARROW_RIGHT},
			{EKeys::Up, FFM_ARROW_UP}, {EKeys::Down, FFM_ARROW_DOWN},
			{EKeys::Home, FFM_HOME}, {EKeys::End, FFM_END},
			{EKeys::PageUp, FFM_PAGE_UP}, {EKeys::PageDown, FFM_PAGE_DOWN}, {EKeys::SpaceBar, FFM_SPACE}};
		if (const uint32* Found = Named.Find(Event.GetKey()))
		{
			return *Found;
		}
		const uint32 Letter = Event.GetCharacter();
		return (Letter >= 'A' && Letter <= 'Z') || (Letter >= '0' && Letter <= '9') ? Letter : 0;
	}

	uint32 WithOf(const FInputEvent& Event)
	{
		// On a Mac, Unreal calls the Cmd key Control.
		return (Event.IsShiftDown() ? FFM_SHIFT : 0) | (Event.IsControlDown() ? FFM_COMMAND : 0) | (Event.IsAltDown() ? FFM_ALT : 0);
	}

	/// Says whether a controller or keyboard and mouse were used last, and lets everything through. A mouse that only
	/// moves says nothing: the left stick moves it too.
	class FFFDeviceWatch : public IInputProcessor
	{
	public:
		explicit FFFDeviceWatch(TFunction<void(bool)> InTold) : Told(MoveTemp(InTold)) {}
		virtual void Tick(const float, FSlateApplication&, TSharedRef<ICursor>) override {}
		virtual bool HandleKeyDownEvent(FSlateApplication&, const FKeyEvent& Event) override
		{
			Told(Event.GetKey().IsGamepadKey());
			return false;
		}
		virtual bool HandleAnalogInputEvent(FSlateApplication&, const FAnalogInputEvent& Event) override
		{
			// A worn stick rests a little beside the middle.
			if (FMath::Abs(Event.GetAnalogValue()) > 0.5f)
			{
				Told(true);
			}
			return false;
		}
		virtual bool HandleMouseButtonDownEvent(FSlateApplication&, const FPointerEvent&) override
		{
			Told(false);
			return false;
		}

	private:
		TFunction<void(bool)> Told;
	};
}

void SFFMenus::Construct(const FArguments& Arguments, TSharedRef<FFFMenusLibrary> InLibrary, FfmMenus* InMenus)
{
	Library = InLibrary;
	Running = InMenus;
	SetCanTick(true);
	// A new picture every frame.
	ForceVolatile(true);
	SetVisibility(EVisibility::HitTestInvisible);
	Watch = MakeShared<FFFDeviceWatch>([this](bool bPad) { Library->pad(Running, bPad ? 1 : 0); });
	FSlateApplication::Get().RegisterInputPreProcessor(Watch);
}

SFFMenus::~SFFMenus()
{
	// It calls into this widget.
	if (Watch && FSlateApplication::IsInitialized())
	{
		FSlateApplication::Get().UnregisterInputPreProcessor(Watch);
	}
	if (Running)
	{
		Library->close(Running);
	}
}

void SFFMenus::Tick(const FGeometry& Geometry, const double Now, const float DeltaTime)
{
	Seconds += DeltaTime;
	// A little play in a resting stick is not meant.
	if (bOpen && Stick.SizeSquared() > 0.04f)
	{
		FSlateApplication& Slate = FSlateApplication::Get();
		const FVector2f Moved = FVector2f(Slate.GetCursorPos()) + Stick * Stick.Size() * 1100.f * DeltaTime;
		Slate.SetCursorPos(FVector2D(Moved));
		const FVector2f At = FVector2f(Geometry.AbsoluteToLocal(FVector2D(Moved))) * Geometry.Scale;
		Library->mouse(Running, At.X, At.Y);
	}
	if (bOpen && FMath::Abs(Scroll) > 0.2f)
	{
		Library->wheel(Running, Scroll * DeltaTime * 8.f);
	}
	const FVector2f Size = FVector2f(Geometry.GetLocalSize()) * Geometry.Scale;
	const FfmPicture* Picture = Library->frame(
		Running, uint32(FMath::Max(0, FMath::RoundToInt32(Size.X))), uint32(FMath::Max(0, FMath::RoundToInt32(Size.Y))), Seconds);
	Parts.Reset();
	if (!Picture)
	{
		return;
	}

	for (size_t I = 0; I < Picture->patch_count; ++I)
	{
		Take(Picture->patches[I]);
	}
	Parts.Reserve(int32(Picture->part_count));
	for (size_t I = 0; I < Picture->part_count; ++I)
	{
		const FfmPart& From = Picture->parts[I];
		FPart& To = Parts.AddDefaulted_GetRef();
		To.Texture = From.texture;
		To.Cut = FSlateRect(From.left, From.top, From.right, From.bottom);
		To.Vertices.Reserve(int32(From.vertex_count));
		for (size_t V = 0; V < From.vertex_count; ++V)
		{
			const FfmVertex& Point = From.vertices[V];
			FSlateVertex& Made = To.Vertices.AddZeroed_GetRef();
			Made.Position = FVector2f(Point.x, Point.y);
			Made.TexCoords[0] = Point.u;
			Made.TexCoords[1] = Point.v;
			Made.TexCoords[2] = Made.TexCoords[3] = 1.f;
			Made.Color = FColor(Point.r, Point.g, Point.b, Point.a);
		}
		To.Indices.Reserve(int32(From.index_count));
		for (size_t V = 0; V < From.index_count; ++V)
		{
			To.Indices.Add(SlateIndex(From.indices[V]));
		}
	}
	for (size_t I = 0; I < Picture->gone_count; ++I)
	{
		Pictures.Remove(Picture->gone[I]);
	}

	const bool bWas = bOpen;
	bOpen = Picture->open != 0;
	if (bOpen != bWas)
	{
		SetVisibility(bOpen ? EVisibility::Visible : EVisibility::HitTestInvisible);
		if (bOpen)
		{
			FSlateApplication::Get().SetKeyboardFocus(SharedThis(this));
		}
		else
		{
			Library->mouse_gone(Running);
			FSlateApplication::Get().SetAllUserFocusToGameViewport();
		}
	}
	// Others may call us back from here, so nothing of the picture is used after it.
	TArray<TPair<FString, FString>> Holds;
	for (size_t I = 0; I < Picture->hold_count; ++I)
	{
		Holds.Emplace(UTF8_TO_TCHAR(Picture->holds[I].kind), UTF8_TO_TCHAR(Picture->holds[I].id));
	}
	TArray<FString> News;
	while (const char* Next = Library->news(Running))
	{
		News.Emplace(UTF8_TO_TCHAR(Next));
	}
	if (bOpen != bWas && OnOpen)
	{
		OnOpen(bOpen);
	}
	for (const TPair<FString, FString>& Hold : Holds)
	{
		if (OnHold)
		{
			OnHold(Hold.Key, Hold.Value);
		}
	}
	for (const FString& Next : News)
	{
		if (OnNews)
		{
			OnNews(Next);
		}
	}
}

void SFFMenus::Take(const FfmPatch& Patch)
{
	const int32 Bytes = int32(Patch.width * Patch.height * 4);
	TUniquePtr<FPicture>& Picture = Pictures.FindOrAdd(Patch.texture);
	if (Patch.whole)
	{
		UTexture2D* Made = UTexture2D::CreateTransient(int32(Patch.width), int32(Patch.height), PF_B8G8R8A8);
		if (!Made)
		{
			Pictures.Remove(Patch.texture);
			return;
		}
		Made->SRGB = true;
		Made->Filter = TF_Bilinear;
		Made->AddressX = TA_Clamp;
		Made->AddressY = TA_Clamp;
		Made->NeverStream = true;
		FTexture2DMipMap& Mip = Made->GetPlatformData()->Mips[0];
		FMemory::Memcpy(Mip.BulkData.Lock(LOCK_READ_WRITE), Patch.pixels, Bytes);
		Mip.BulkData.Unlock();
		Made->UpdateResource();

		Picture = MakeUnique<FPicture>();
		Picture->Texture.Reset(Made);
		Picture->Brush.SetResourceObject(Made);
		Picture->Brush.ImageSize = FVector2f(Patch.width, Patch.height);
		Picture->Brush.DrawAs = ESlateBrushDrawType::Image;
	}
	else if (Picture)
	{
		// Unreal copies later, on another thread, so it gets its own bytes.
		uint8* Copy = static_cast<uint8*>(FMemory::Malloc(Bytes));
		FMemory::Memcpy(Copy, Patch.pixels, Bytes);
		FUpdateTextureRegion2D* Region = new FUpdateTextureRegion2D(Patch.x, Patch.y, 0, 0, Patch.width, Patch.height);
		Picture->Texture->UpdateTextureRegions(0, 1, Region, Patch.width * 4, 4, Copy,
			[](uint8* Pixels, const FUpdateTextureRegion2D* Regions)
			{
				FMemory::Free(Pixels);
				delete Regions;
			});
	}
}

int32 SFFMenus::OnPaint(const FPaintArgs& Arguments, const FGeometry& Geometry, const FSlateRect& Cut,
	FSlateWindowElementList& Out, int32 Layer, const FWidgetStyle& Style, bool bEnabled) const
{
	const FVector2f Corner = FVector2f(Geometry.GetAbsolutePosition());
	FSlateRenderer* Renderer = FSlateApplication::Get().GetRenderer();
	for (const FPart& Part : Parts)
	{
		const TUniquePtr<FPicture>* Picture = Pictures.Find(Part.Texture);
		if (!Picture || !*Picture)
		{
			continue;
		}
		const FSlateResourceHandle Handle = Renderer->GetResourceHandle((*Picture)->Brush);
		TArray<FSlateVertex> Placed = Part.Vertices;
		for (FSlateVertex& Vertex : Placed)
		{
			Vertex.Position += Corner;
		}
		Out.PushClip(FSlateClippingZone(Part.Cut.OffsetBy(FVector2D(Corner))));
		// Slate may join and reorder what lies on one layer; ours has an order.
		FSlateDrawElement::MakeCustomVerts(
			Out, ++Layer, Handle, Placed, Part.Indices, nullptr, 0, 0, ESlateDrawEffect::PreMultipliedAlpha);
		Out.PopClip();
	}
	return Layer;
}

void SFFMenus::Mouse(const FGeometry& Geometry, const FPointerEvent& Event)
{
	const FVector2f At = FVector2f(Geometry.AbsoluteToLocal(Event.GetScreenSpacePosition())) * Geometry.Scale;
	Library->mouse(Running, At.X, At.Y);
}

FReply SFFMenus::OnMouseMove(const FGeometry& Geometry, const FPointerEvent& Event)
{
	Mouse(Geometry, Event);
	return FReply::Handled();
}

void SFFMenus::OnMouseLeave(const FPointerEvent& Event)
{
	SLeafWidget::OnMouseLeave(Event);
	if (!HasMouseCapture())
	{
		Library->mouse_gone(Running);
	}
}

bool SFFMenus::Catch(const FKey& Key)
{
	return bOpen && Library->pressed(Running, TCHAR_TO_UTF8(*Key.ToString())) != 0;
}

FReply SFFMenus::OnMouseButtonDown(const FGeometry& Geometry, const FPointerEvent& Event)
{
	if (Catch(Event.GetEffectingButton()))
	{
		return FReply::Handled();
	}
	Mouse(Geometry, Event);
	Library->button(Running, ButtonOf(Event.GetEffectingButton()), 1);
	// A lever goes on following the mouse outside the window.
	return FReply::Handled().CaptureMouse(SharedThis(this)).SetUserFocus(SharedThis(this), EFocusCause::Mouse);
}

FReply SFFMenus::OnMouseButtonDoubleClick(const FGeometry& Geometry, const FPointerEvent& Event)
{
	return OnMouseButtonDown(Geometry, Event);
}

FReply SFFMenus::OnMouseButtonUp(const FGeometry& Geometry, const FPointerEvent& Event)
{
	Mouse(Geometry, Event);
	Library->button(Running, ButtonOf(Event.GetEffectingButton()), 0);
	return FReply::Handled().ReleaseMouseCapture();
}

FReply SFFMenus::OnMouseWheel(const FGeometry& Geometry, const FPointerEvent& Event)
{
	Library->wheel(Running, Event.GetWheelDelta());
	return FReply::Handled();
}

FReply SFFMenus::Key(const FKeyEvent& Event, bool bDown)
{
	// Also without a key they know, so that Shift and Ctrl arrive.
	Library->key(Running, KeyOf(Event), bDown, WithOf(Event));
	return bOpen ? FReply::Handled() : FReply::Unhandled();
}

FReply SFFMenus::OnAnalogValueChanged(const FGeometry& Geometry, const FAnalogInputEvent& Event)
{
	if (Event.GetKey() == EKeys::Gamepad_LeftX)
	{
		Stick.X = Event.GetAnalogValue();
	}
	else if (Event.GetKey() == EKeys::Gamepad_LeftY)
	{
		Stick.Y = -Event.GetAnalogValue();
	}
	else if (Event.GetKey() == EKeys::Gamepad_RightY)
	{
		Scroll = Event.GetAnalogValue();
	}
	return bOpen ? FReply::Handled() : FReply::Unhandled();
}

FReply SFFMenus::OnKeyDown(const FGeometry& Geometry, const FKeyEvent& Event)
{
	// A settings row that waits for a button gets every one, A and B as well.
	const bool bPad = Event.GetKey().IsGamepadKey();
	if (bPad && !Event.IsRepeat() && Catch(Event.GetKey()))
	{
		return FReply::Handled();
	}
	// On a controller, A presses what the pointer is on and B goes back.
	if (bOpen && Event.GetKey() == EKeys::Gamepad_FaceButton_Bottom)
	{
		Library->button(Running, ButtonOf(EKeys::LeftMouseButton), 1);
		return FReply::Handled();
	}
	if (bOpen && Event.GetKey() == EKeys::Gamepad_FaceButton_Right)
	{
		return Key(FKeyEvent(EKeys::Escape, FModifierKeysState(), Event.GetUserIndex(), false, 0, 0), true);
	}
	if (!bPad && !Event.IsRepeat() && Catch(Event.GetKey()))
	{
		return FReply::Handled();
	}
	return Key(Event, true);
}

FReply SFFMenus::OnKeyUp(const FGeometry& Geometry, const FKeyEvent& Event)
{
	if (bOpen && Event.GetKey() == EKeys::Gamepad_FaceButton_Bottom)
	{
		Library->button(Running, ButtonOf(EKeys::LeftMouseButton), 0);
		return FReply::Handled();
	}
	if (bOpen && Event.GetKey() == EKeys::Gamepad_FaceButton_Right)
	{
		return Key(FKeyEvent(EKeys::Escape, FModifierKeysState(), Event.GetUserIndex(), false, 0, 0), false);
	}
	return Key(Event, false);
}

FReply SFFMenus::OnKeyChar(const FGeometry& Geometry, const FCharacterEvent& Event)
{
	const TCHAR Text[] = {Event.GetCharacter(), 0};
	Library->text(Running, TCHAR_TO_UTF8(Text));
	return FReply::Handled();
}
