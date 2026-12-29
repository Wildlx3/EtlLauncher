"""Run after all seven patches on the selected Modrinth checkout."""
import json
import os
import unittest
from pathlib import Path

PROJECT = Path(__file__).resolve().parents[1]
ROOT = PROJECT / "upstream"
APP = ROOT / "apps/app-frontend/src"
SHARED = ROOT / "packages/ui/src/layouts/shared"


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


class PatchedLauncher(unittest.TestCase):
    def test_brand_and_build_identity(self):
        config = json.loads(read(ROOT / "apps/app/tauri.conf.json"))
        self.assertEqual(config["identifier"], "com.eternal.launcher")
        self.assertEqual(config["mainBinaryName"], "EternalLauncher")
        updates = APP / "features/eternal-updates"
        self.assertEqual(json.loads(read(updates / "upstream-build.json"))["tag"], os.environ["ETERNAL_UPSTREAM_TAG"])
        self.assertEqual(read(updates / "eternal-version.json"), read(PROJECT / "branding/eternal-version.json"))
        version = json.loads(read(updates / "eternal-version.json"))["version"]
        self.assertEqual(config["version"], ".".join(str(int(n)) for n in version.split(".")))
        diagnostics = read(ROOT / "packages/app-lib/src/api/debug_info.rs")
        self.assertIn(f'"app_version": "EternalLauncher {version}"', diagnostics)
        self.assertIn(f'"modrinth_version": "{os.environ["ETERNAL_UPSTREAM_TAG"]}"', diagnostics)
        index = read(APP.parent / "index.html")
        self.assertLess(index.index("/global.css"), index.index("/src/eternal-theme.css"))
        self.assertIn("<EternalReleaseNotice />", read(APP / "app/shell/title-bar/action-bar.vue"))

    def test_diagnostics_remain_available_without_ad_reporting(self):
        settings = read(APP / "features/settings/system/troubleshooting-settings.vue")
        self.assertNotIn("get_ads_debug_state", settings)
        self.assertNotIn("copy-ad-details", settings)
        self.assertIn('@click="handleExportDebugInfo"', settings)
        self.assertIn("<LoaderCircleIcon", settings)
        self.assertRegex(settings, r"import \{[^}]*\bLoaderCircleIcon\b[^}]*\} from '@modrinth/assets'")
        instance = read(APP / "features/instances/settings-modal/troubleshooting-settings.vue")
        self.assertIn("getContentList(", instance)
        self.assertIn("paste.modrinth.com", instance)
        self.assertIn("debugInfoExports", instance)

    def test_content_groups_and_browse_controls(self):
        content = read(SHARED / "content-tab/layout.vue")
        self.assertIn('v-model:group-by="groupBy"', content)
        self.assertIn(':draggable="grouping.customGrouped.value"', content)
        browse = read(SHARED / "browse-tab/components/BrowseToolbar.vue")
        self.assertRegex(browse, r'<ListToolbar\s+v-else\s+class="eternal-browse-toolbar"\s+v-model:search=')
        self.assertIn("projectTypeTabs", browse)
        self.assertIn("card-surface", read(ROOT / "packages/ui/src/components/project/card/ProjectCard.vue"))

    def test_sidebar_and_skins(self):
        sidebar = read(APP / "app/shell/sidebar/index.vue")
        self.assertEqual(sidebar.count("eternal-sidebar-module"), 2)
        self.assertIn("<FriendsList", sidebar)
        self.assertIn("<EternalWelcomeSidebar", sidebar)
        skins = read(APP / "pages/Skins.vue")
        self.assertIn('v-model="skinSearch"', skins)
        self.assertIn('@click="openAddSkinFileBrowser"', skins)
        self.assertIn("<VirtualSkinSectionList", skins)

    def test_privacy_and_updates(self):
        app = read(APP / "App.vue")
        self.assertNotIn("init_ads_window(", app)
        self.assertNotIn("prefetchHostingData(", app)
        self.assertNotIn("setupErrorReporting(", read(APP / "main.js"))
        self.assertIn("settings.telemetry = false", read(ROOT / "packages/app-lib/src/api/settings.rs"))
        analytics = read(ROOT / "packages/app-lib/src/state/app_analytics.rs")
        guard = "if installation_id.is_none() {\n        return None;\n    }"
        self.assertIn(guard, analytics)
        self.assertLess(analytics.index(guard), analytics.index("AppAnalytics::new("))
        if "ModrinthCredentials::get_active" in analytics:
            self.assertLess(analytics.index(guard), analytics.index("ModrinthCredentials::get_active"))
        self.assertIn('option_env!("ETERNAL_DISCORD_CLIENT_ID")', read(ROOT / "packages/app-lib/src/state/discord.rs"))
        self.assertIn("async function areUpdatesEnabled() {\n\treturn false", read(APP / "helpers/utils.js"))


if __name__ == "__main__":
    unittest.main(verbosity=2)
