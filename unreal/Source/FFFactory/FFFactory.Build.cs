using System.IO;
using UnrealBuildTool;

public class FFFactory : ModuleRules
{
	public FFFactory(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
		PublicDependencyModuleNames.AddRange(new[] { "Core", "CoreUObject", "Engine", "FFLink" });
		PrivateDependencyModuleNames.AddRange(new[] { "Json", "RenderCore", "RHI" });
		// ff_draw.h: the lists of what there is to draw.
		PrivateIncludePaths.Add(Path.GetFullPath(Path.Combine(ModuleDirectory, "../../../crates/drawing/include")));
	}
}
