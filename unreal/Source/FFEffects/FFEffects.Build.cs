using UnrealBuildTool;

/// Rain, leaves, the clouds of flasks and the light on smoke. Which machine smokes is in FFFactory.
public class FFEffects : ModuleRules
{
	public FFEffects(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
		PublicDependencyModuleNames.AddRange(new[] { "Core", "CoreUObject", "Engine", "FFLink" });
		PrivateDependencyModuleNames.Add("RHI");
	}
}
