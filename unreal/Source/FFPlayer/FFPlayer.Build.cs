using UnrealBuildTool;

public class FFPlayer : ModuleRules
{
	public FFPlayer(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
		PublicDependencyModuleNames.AddRange(new[] { "Core", "CoreUObject", "Engine", "FFLink", "InputCore" });
		PrivateDependencyModuleNames.AddRange(new[] { "Json", "Slate", "SlateCore" });
	}
}
