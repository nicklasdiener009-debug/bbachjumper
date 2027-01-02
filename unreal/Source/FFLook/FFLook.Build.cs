using UnrealBuildTool;

public class FFLook : ModuleRules
{
	public FFLook(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
		PublicDependencyModuleNames.AddRange(new[] { "Core", "CoreUObject", "Engine" });
		PrivateDependencyModuleNames.AddRange(new[] { "FFLink", "Json", "MeshDescription", "StaticMeshDescription" });
	}
}
