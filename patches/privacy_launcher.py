#!/usr/bin/env python3
"""Disable optional EternalLauncher telemetry without breaking local diagnostics.

Applies to a fresh upstream modrinth/code checkout. Fail closed if an
upstream change invalidates any guarded replacement.
"""
from __future__ import annotations

from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "upstream"
FRONTEND = ROOT / "apps/app-frontend/src"


def replace_once(path: Path, before: str, after: str) -> None:
    source = path.read_text(encoding="utf-8")
    count = source.count(before)
    if count != 1:
        raise RuntimeError(
            f"Expected exactly one telemetry match in {path.relative_to(ROOT)} "
            f"but found {count}: {before[:70]!r}"
        )
    path.write_text(source.replace(before, after, 1), encoding="utf-8")


def main() -> None:
    # Do not initialize the production Sentry SDK (error reporting and 10%
    # sampled browser traces) when starting the desktop UI. Vue still logs
    # uncaught errors to the normal local browser/devtools console.
    entrypoint = FRONTEND / "main.js"
    replace_once(entrypoint, "import { setupErrorReporting } from '@/helpers/error-reporting'\n", "")
    replace_once(entrypoint, "setupErrorReporting(app, router)\n", "")

    # Force the saved preference off for both the legacy and native analytics implementations.
    rust_settings = ROOT / "packages/app-lib/src/state/settings.rs"
    replace_once(
        rust_settings,
        "            telemetry: res.telemetry == 1,\n",
        "            telemetry: false, // EternalLauncher: no optional usage analytics\n",
    )
    replace_once(
        rust_settings,
        "            self.telemetry,\n",
        "            false, // EternalLauncher: persist telemetry disabled\n",
    )

    # Modrinth 0.23.6 changed the privacy component and introduced native analytics.
    # Recognize only the two reviewed layouts. Unknown or ambiguous layouts still fail closed.
    privacy_page = FRONTEND / "features/settings/account/privacy-settings.vue"
    privacy_source = privacy_page.read_text(encoding="utf-8")
    legacy_toggle = "<Toggle id=\"opt-out-analytics\" v-model=\"settings.telemetry\" />"
    native_toggle = "<Toggle\n\t\t\t\t\tid=\"opt-out-analytics\"\n\t\t\t\t\tv-model=\"settings.telemetry\"\n\t\t\t\t\taria-labelledby=\"enable-telemetry-label\"\n\t\t\t\t\taria-describedby=\"enable-telemetry-description\"\n\t\t\t\t/>"
    legacy_count = privacy_source.count(legacy_toggle)
    native_count = privacy_source.count(native_toggle)
    native_analytics = ROOT / "packages/app-lib/src/state/app_analytics.rs"
    if (legacy_count, native_count) == (1, 0) and not native_analytics.exists():
        replace_once(
            privacy_page,
            "<Toggle id=\"opt-out-analytics\" v-model=\"settings.telemetry\" />",
            "<Toggle id=\"opt-out-analytics\" :model-value=\"false\" disabled />",
        )
        replace_once(
            privacy_page,
            "defaultMessage:\n\t\t\t'Modrinth collects anonymized analytics and usage data to improve our user experience and customize your experience. By disabling this option, you opt out and your data will no longer be collected.',",
            "defaultMessage:\n\t\t\t'Optional usage analytics and remote error reporting are disabled in Eternal. Local logs and necessary online features still work.',",
        )
    elif (legacy_count, native_count) == (0, 1) and native_analytics.is_file():
        replace_once(
            privacy_page,
            "<Toggle\n\t\t\t\t\tid=\"opt-out-analytics\"\n\t\t\t\t\tv-model=\"settings.telemetry\"\n\t\t\t\t\taria-labelledby=\"enable-telemetry-label\"\n\t\t\t\t\taria-describedby=\"enable-telemetry-description\"\n\t\t\t\t/>",
            "<Toggle\n\t\t\t\t\tid=\"opt-out-analytics\"\n\t\t\t\t\t:model-value=\"false\"\n\t\t\t\t\tdisabled\n\t\t\t\t\taria-labelledby=\"enable-telemetry-label\"\n\t\t\t\t\taria-describedby=\"enable-telemetry-description\"\n\t\t\t\t/>",
        )
        replace_once(
            privacy_page,
            "defaultMessage:\n\t\t\t\"Modrinth collects analytics and usage data, such as which features are used, to help us improve the app. This data isn't linked to your name, email, or Modrinth account. By disabling this option, you opt out and your data will no longer be collected.\",",
            "defaultMessage:\n\t\t\t'Optional usage analytics and remote error reporting are disabled in Eternal. Local logs and necessary online features still work.',",
        )
        replace_once(
            privacy_page,
            "id: 'app.settings.privacy.telemetry.installation-id.description'",
            "id: 'eternal.settings.privacy.telemetry.installation-id.description'",
        )
        replace_once(
            privacy_page,
            "\"The installation ID is a randomly generated identifier for this copy of the Modrinth app. It isn't linked to your name, email, or account.\",",
            "'Eternal does not create an analytics installation ID because optional telemetry is disabled.',",
        )
        replace_once(
            privacy_page,
            ":disabled=\"!settings.telemetry || resettingInstallationId\"",
            "disabled",
        )
        replace_once(
            (ROOT / "packages/app-lib/src/api/settings.rs"),
            "pub async fn set(settings: Settings) -> crate::Result<()> {\n",
            "pub async fn set(mut settings: Settings) -> crate::Result<()> {\n    settings.telemetry = false; // EternalLauncher: reject attempts to enable analytics\n",
        )
        replace_once(
            native_analytics,
            "    let (Some(os), Some(arch)) = (AppOs::current(), AppArch::current()) else {",
            "    // EternalLauncher: do not create the analytics client when opted out.\n    // sync_installation_id above has already removed any stored analytics ID.\n    if installation_id.is_none() {\n        return None;\n    }\n\n    let (Some(os), Some(arch)) = (AppOs::current(), AppArch::current()) else {",
        )
    else:
        raise RuntimeError(
            "Unrecognized or ambiguous Modrinth telemetry layout; refusing to build."
        )

    replace_once(
        privacy_page,
        "id: 'app.settings.privacy.telemetry.description'",
        "id: 'eternal.settings.privacy.telemetry.description'",
    )

    # All formats go through useCopyAsPaste, even names and file names.
    replace_once(
        FRONTEND / "features/instances/settings-modal/troubleshooting-settings.vue",
        "id: 'instance.settings.tabs.troubleshooting.content-list.description',\n"
        "\t\tdefaultMessage:\n"
        "\t\t\t'Copy a link listing everything installed in this instance, handy when asking for help.',",
        "id: 'eternal.instance.troubleshooting.content-list.description',\n"
        "\t\tdefaultMessage:\n"
        "\t\t\t'Al copiar la lista en cualquier formato, se intenta subir a paste.modrinth.com "
        "para obtener un enlace. Si falla, se copia el texto localmente.',",
    )

    print("EternalLauncher: optional telemetry disabled; Sentry not initialized.")
    print("Local logs, download/network APIs and Discord Rich Presence remain unchanged.")


if __name__ == "__main__":
    main()
