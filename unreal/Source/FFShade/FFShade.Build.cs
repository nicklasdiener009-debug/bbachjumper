using UnrealBuildTool;

public class FFShade : ModuleRules
{
	public FFShade(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
		// Loaded before the engine compiles its shaders, so none of our own modules may stand here.
		PublicDependencyModuleNames.AddRange(new[] { "Core" });
		PrivateDependencyModuleNames.AddRange(new[] { "CoreUObject", "Engine", "RenderCore", "Renderer", "RHI" });
	}
}
