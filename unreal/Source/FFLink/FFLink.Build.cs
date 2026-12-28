using System.IO;
using UnrealBuildTool;

/// The only module that touches the Rust library. It is loaded while running, so the project
/// compiles without it; only its headers are needed.
public class FFLink : ModuleRules
{
	public FFLink(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
		PublicDependencyModuleNames.AddRange(new[] { "Core", "CoreUObject", "Engine" });

		PrivateDependencyModuleNames.AddRange(new[] { "RHI" });

		// Friends through Steam. Its library comes with the engine; nothing of it is in the repository.
		bool bSteam = Target.Platform == UnrealTargetPlatform.Win64 || Target.Platform == UnrealTargetPlatform.Mac;
		if (bSteam)
		{
			AddEngineThirdPartyPrivateStaticDependencies(Target, "Steamworks");
		}
		PrivateDefinitions.Add("FF_STEAM=" + (bSteam ? "1" : "0"));

		// FF_CORE names another checkout of this repository to take the library from.
		string Core = System.Environment.GetEnvironmentVariable("FF_CORE") ?? Path.Combine(ModuleDirectory, "../../..");
		string Header = Path.GetFullPath(Path.Combine(Core, "crates/client-core/include"));
		if (!File.Exists(Path.Combine(Header, "ff_client.h")))
		{
			throw new BuildException("ff_client.h is missing in " + Header);
		}
		PublicSystemIncludePaths.Add(Header);
		// ff_game.h and what it names: the lists of what there is to draw, and the menus.
		PublicSystemIncludePaths.Add(Path.GetFullPath(Path.Combine(Core, "crates/client-lib/include")));
		PublicSystemIncludePaths.Add(Path.GetFullPath(Path.Combine(Core, "crates/drawing/include")));
		PublicSystemIncludePaths.Add(Path.GetFullPath(Path.Combine(Core, "crates/menus/include")));
		PublicSystemIncludePaths.Add(Path.GetFullPath(Path.Combine(Core, "crates/weather/include")));

		string Name = Target.Platform == UnrealTargetPlatform.Win64 ? "ff_game.dll"
			: Target.Platform == UnrealTargetPlatform.Mac ? "libff_game.dylib" : "libff_game.so";
		string Library = Path.GetFullPath(Path.Combine(ModuleDirectory, "../../Library", Target.Platform.ToString(), Name));
		if (File.Exists(Library))
		{
			RuntimeDependencies.Add(Library);
		}
	}
}
