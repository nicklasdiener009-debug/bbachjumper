#include "FFShade.h"
#include "DataDrivenShaderPlatformInfo.h"
#include "FXRenderingUtils.h"
#include "GlobalShader.h"
#include "HAL/IConsoleManager.h"
#include "Misc/App.h"
#include "Misc/Paths.h"
#include "Modules/ModuleManager.h"
#include "PixelShaderUtils.h"
#include "RenderGraphBuilder.h"
#include "RenderGraphUtils.h"
#include "RenderingThread.h"
#include "SceneView.h"
#include "SceneViewExtension.h"
#include "ShaderCore.h"
#include "ShaderParameterStruct.h"

DEFINE_LOG_CATEGORY_STATIC(LogFFShade, Log, All);

static TAutoConsoleVariable<int32> CVarShade(TEXT("ff.Shade"), 0,
	TEXT("1: our own shade for the light of the sky and our own bounced sunlight. For levels without the engine's."), ECVF_RenderThreadSafe);

static TAutoConsoleVariable<float> CVarShadeSky(TEXT("ff.Shade.Sky"), 1.f,
	TEXT("How much of our shade the light of the sky gets, 0 to 1."), ECVF_RenderThreadSafe);
static TAutoConsoleVariable<float> CVarShadeBack(TEXT("ff.Shade.Back"), 1.f,
	TEXT("The bounced sunlight, times this."), ECVF_RenderThreadSafe);

BEGIN_SHADER_PARAMETER_STRUCT(FFFShadeParameters, )
	SHADER_PARAMETER_STRUCT_REF(FViewUniformShaderParameters, View)
	SHADER_PARAMETER_RDG_TEXTURE(Texture2D, Depth)
	SHADER_PARAMETER_RDG_TEXTURE(Texture2D, Normals)
	SHADER_PARAMETER_RDG_TEXTURE(Texture2D, Colours)
	SHADER_PARAMETER_TEXTURE(Texture3D, Sky0)
	SHADER_PARAMETER_TEXTURE(Texture3D, Sky1)
	SHADER_PARAMETER_TEXTURE(Texture3D, Sky2)
	SHADER_PARAMETER_TEXTURE(Texture3D, Back0)
	SHADER_PARAMETER_TEXTURE(Texture3D, Back1)
	SHADER_PARAMETER_TEXTURE(Texture3D, Back2)
	SHADER_PARAMETER_SAMPLER(SamplerState, Between)
	SHADER_PARAMETER_ARRAY(FVector4f, Box, [FFFShade::Levels])
	SHADER_PARAMETER(FVector3f, Cells)
	SHADER_PARAMETER(FVector2f, Strength)
	RENDER_TARGET_BINDING_SLOTS()
END_SHADER_PARAMETER_STRUCT()

class FFFShadeSkyPS : public FGlobalShader
{
public:
	DECLARE_GLOBAL_SHADER(FFFShadeSkyPS);
	using FParameters = FFFShadeParameters;
	SHADER_USE_PARAMETER_STRUCT(FFFShadeSkyPS, FGlobalShader);
	static bool ShouldCompilePermutation(const FGlobalShaderPermutationParameters& Parameters)
	{
		return IsFeatureLevelSupported(Parameters.Platform, ERHIFeatureLevel::SM5);
	}
};
IMPLEMENT_GLOBAL_SHADER(FFFShadeSkyPS, "/FactoryFighter/Shade.usf", "SkyPS", SF_Pixel);

class FFFShadeBackPS : public FGlobalShader
{
public:
	DECLARE_GLOBAL_SHADER(FFFShadeBackPS);
	using FParameters = FFFShadeParameters;
	SHADER_USE_PARAMETER_STRUCT(FFFShadeBackPS, FGlobalShader);
	static bool ShouldCompilePermutation(const FGlobalShaderPermutationParameters& Parameters)
	{
		return IsFeatureLevelSupported(Parameters.Platform, ERHIFeatureLevel::SM5);
	}
};
IMPLEMENT_GLOBAL_SHADER(FFFShadeBackPS, "/FactoryFighter/Shade.usf", "BackPS", SF_Pixel);

/// Lives on the drawing thread, apart from its making and `IsActiveThisFrame_Internal`.
class FFFShadeView : public FSceneViewExtensionBase
{
public:
	explicit FFFShadeView(const FAutoRegister& Register) : FSceneViewExtensionBase(Register) {}

	virtual void SetupViewFamily(FSceneViewFamily&) override {}
	virtual void SetupView(FSceneViewFamily&, FSceneView&) override {}
	virtual void BeginRenderViewFamily(FSceneViewFamily&) override {}
	virtual bool IsActiveThisFrame_Internal(const FSceneViewExtensionContext&) const override { return FFFShade::IsOn(); }

	virtual void PostRenderBasePassDeferred_RenderThread(FRDGBuilder& Graph, FSceneView& View, const FRenderTargetBindingSlots& Targets,
		TRDGUniformBufferRef<FSceneTextureUniformParameters>) override
	{
		// Pictures of single things and of the sky have other places than the eye.
		if (View.bIsSceneCapture || View.bIsReflectionCapture)
		{
			return;
		}
		if (!Boxes[0].Sky || !Boxes[1].Sky || !Boxes[2].Sky)
		{
			UE_CLOG(!bWaited, LogFFShade, Display, TEXT("Waiting for the boxes: %d %d %d."), Boxes[0].Sky.IsValid(), Boxes[1].Sky.IsValid(), Boxes[2].Sky.IsValid());
			bWaited = true;
			return;
		}
		FRDGTextureRef Light = Targets[0].GetTexture(), Normals = nullptr, Colours = nullptr;
		FRDGTextureRef Depth = Targets.DepthStencil.GetTexture();
		// Their places change with the project's settings, their names don't.
		for (int32 i = 1; i < MaxSimultaneousRenderTargets; ++i)
		{
			if (FRDGTextureRef Each = Targets[i].GetTexture())
			{
				Normals = FCString::Stricmp(Each->Name, TEXT("GBufferA")) == 0 ? Each : Normals;
				Colours = FCString::Stricmp(Each->Name, TEXT("GBufferC")) == 0 ? Each : Colours;
			}
		}
		if (!Light || !Normals || !Colours || !Depth)
		{
			UE_CLOG(!bTold, LogFFShade, Warning, TEXT("No shade: light %d, normals %d, colours %d, depth %d."), Light != nullptr, Normals != nullptr, Colours != nullptr, Depth != nullptr);
			bTold = true;
			return;
		}
		UE_CLOG(!bTold, LogFFShade, Display, TEXT("Our own shade is drawn."));
		bTold = true;

		const auto Fill = [&](FRDGTextureRef To, FRDGTextureRef Read)
		{
			FFFShadeParameters* P = Graph.AllocParameters<FFFShadeParameters>();
			P->View = View.ViewUniformBuffer;
			P->Depth = Depth;
			P->Normals = Normals;
			P->Colours = Read;
			P->Sky0 = Boxes[0].Sky;
			P->Sky1 = Boxes[1].Sky;
			P->Sky2 = Boxes[2].Sky;
			P->Back0 = Boxes[0].Back;
			P->Back1 = Boxes[1].Back;
			P->Back2 = Boxes[2].Back;
			P->Between = TStaticSamplerState<SF_Bilinear, AM_Clamp, AM_Clamp, AM_Clamp>::GetRHI();
			for (int32 i = 0; i < FFFShade::Levels; ++i)
			{
				// Near the eye the numbers are small, however far that is from the middle of the land.
				P->Box[i] = FVector4f(FVector3f(Boxes[i].Corner + View.ViewMatrices.GetPreViewTranslation()), Boxes[i].Cell);
			}
			P->Cells = FVector3f(Boxes[0].Size);
			P->Strength = FVector2f(CVarShadeSky.GetValueOnRenderThread(), CVarShadeBack.GetValueOnRenderThread());
			P->RenderTargets[0] = FRenderTargetBinding(To, ERenderTargetLoadAction::ELoad);
			return P;
		};
		const FIntRect Rect = UE::FXRenderingUtils::GetRawViewRectUnsafe(View);
		const FGlobalShaderMap* Shaders = GetGlobalShaderMap(View.GetFeatureLevel());

		RDG_EVENT_SCOPE(Graph, "FFShade");
		// First the bounced light, which reads the colours; then the shade goes into the last part of the same texture.
		FPixelShaderUtils::AddFullscreenPass(Graph, Shaders, RDG_EVENT_NAME("FFShade back"), TShaderMapRef<FFFShadeBackPS>(Shaders), Fill(Light, Colours), Rect,
			TStaticBlendState<CW_RGB, BO_Add, BF_One, BF_One>::GetRHI());
		// There the engine keeps how much of the light of the sky a pixel gets: ours is a further factor.
		FPixelShaderUtils::AddFullscreenPass(Graph, Shaders, RDG_EVENT_NAME("FFShade sky"), TShaderMapRef<FFFShadeSkyPS>(Shaders), Fill(Colours, nullptr), Rect,
			TStaticBlendState<CW_ALPHA, BO_Add, BF_Zero, BF_One, BO_Add, BF_Zero, BF_SourceAlpha>::GetRHI());
	}

	struct FLit
	{
		FTextureRHIRef Sky, Back;
		FVector Corner = FVector::ZeroVector;
		float Cell = 100.f;
		/// To the east, to the north, up.
		FIntVector Size = FIntVector::ZeroValue;
	};
	FLit Boxes[FFFShade::Levels];

private:
	bool bTold = false;
	bool bWaited = false;
};

static TSharedPtr<FFFShadeView, ESPMode::ThreadSafe> ShadeView;

bool FFFShade::IsOn()
{
	return CVarShade.GetValueOnAnyThread() != 0;
}

void FFFShade::Clear()
{
	if (ShadeView)
	{
		ENQUEUE_RENDER_COMMAND(FFShadeClear)([View = ShadeView](FRHICommandListImmediate&)
		{
			for (FFFShadeView::FLit& Box : View->Boxes)
			{
				Box = {};
			}
		});
	}
}

void FFFShade::Put(int32 Level, const FVector& Corner, float Cell, const FIntVector& Size, const uint8* Sky, const uint8* Back)
{
	if (Level < 0 || Level >= Levels || !Sky || !Back || !FApp::CanEverRender())
	{
		return;
	}
	if (!ShadeView)
	{
		ShadeView = FSceneViewExtensions::NewExtension<FFFShadeView>();
		UE_LOG(LogFFShade, Display, TEXT("The first box has come."));
	}
	const int32 Bytes = Size.X * Size.Y * Size.Z * 4;
	ENQUEUE_RENDER_COMMAND(FFShadePut)([View = ShadeView, Level, Corner, Cell, Size, Sky = TArray<uint8>(Sky, Bytes), Back = TArray<uint8>(Back, Bytes)](FRHICommandListImmediate& List)
	{
		FFFShadeView::FLit& Box = View->Boxes[Level];
		const auto Write = [&](FTextureRHIRef& To, const TArray<uint8>& From)
		{
			if (!To || Box.Size != Size)
			{
				To = List.CreateTexture(FRHITextureCreateDesc::Create3D(TEXT("FFShade"), Size.X, Size.Y, Size.Z, PF_R8G8B8A8)
					.SetFlags(ETextureCreateFlags::ShaderResource)
					.SetInitialState(ERHIAccess::SRVMask));
			}
			List.UpdateTexture3D(To, 0, FUpdateTextureRegion3D(0, 0, 0, 0, 0, 0, Size.X, Size.Y, Size.Z), Size.X * 4, Size.X * Size.Y * 4, From.GetData());
		};
		Write(Box.Sky, Sky);
		Write(Box.Back, Back);
		Box.Corner = Corner;
		Box.Cell = Cell;
		Box.Size = Size;
	});
}

class FFFShadeModule : public IModuleInterface
{
public:
	virtual void StartupModule() override
	{
		UE_LOG(LogFFShade, Warning, TEXT("SEARCH the module starts."));
		// A finished game has its shaders compiled and no such folder.
		const FString Folder = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / TEXT("Shaders/Shade"));
		if (FPaths::DirectoryExists(Folder))
		{
			AddShaderSourceDirectoryMapping(TEXT("/FactoryFighter"), Folder);
		}
	}

	virtual void ShutdownModule() override
	{
		ShadeView.Reset();
	}
};

IMPLEMENT_MODULE(FFFShadeModule, FFShade)
