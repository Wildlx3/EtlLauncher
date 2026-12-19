#!/usr/bin/env python3
"""Small, guarded UI fixes for EternalLauncher on Modrinth App.

No changes to game launching, skin selection, user data, or Rust.
Patch only well-known Vue markers; fail the build if upstream changes.
"""
from __future__ import annotations

import re
from pathlib import Path

BASE = Path(__file__).resolve().parents[1]
FRONTEND = BASE / "upstream/apps/app-frontend/src"
LIBRARY = FRONTEND / "features/library/pages/library-page/components"


def replace_once(path: Path, before: str, after: str) -> None:
    source = path.read_text(encoding="utf-8")
    found = source.count(before)
    if found != 1:
        raise RuntimeError(
            f"Eternal UI polish: expected one occurrence in {path.name}, "
            f"found {found}: {before[:72]!r}"
        )
    path.write_text(source.replace(before, after, 1), encoding="utf-8")


def mark_icon(match: re.Match[str], icon: str, marker: str) -> str:
    attrs = match[1]
    attrs, count = re.subn(r' class="([^"]*)"', rf' class="{marker} \1"', attrs, count=1)
    if not count:
        attrs = f' class="{marker}"' + attrs
    return f'<{icon}{attrs.rstrip()} />'


def style_game_actions() -> None:
    paths = (
        LIBRARY / "instance-group/instance-card.vue",
        FRONTEND / "components/ui/Instance.vue",
        LIBRARY / "recent-worlds-list/instance-item.vue",
        FRONTEND / "features/worlds/WorldItem.vue",
        FRONTEND / "pages/instance/components/page-header/index.vue",
    )
    for path in paths:
        source = path.read_text(encoding="utf-8")
        for icon, marker in (("PlayIcon", "eternal-play-glyph"), ("StopCircleIcon", "eternal-stop-glyph")):
            source, count = re.subn(
                rf'<{icon}(?=[\s/>])([^<>]*?)/>',
                lambda match: mark_icon(match, icon, marker),
                source,
            )
            if not count:
                raise RuntimeError(f"Eternal UI polish: missing {icon} in {path.relative_to(FRONTEND)}")
        path.write_text(source, encoding="utf-8")

    replace_once(
        LIBRARY / "recent-worlds-list/instance-item.vue",
        ':disabled="playDisabled"\n\t\t\t\t\t\ttype="colored"',
        'class="eternal-play-action"\n\t\t\t\t\t\t:disabled="playDisabled"\n\t\t\t\t\t\ttype="colored"',
    )
    replace_once(
        FRONTEND / "features/worlds/WorldItem.vue",
        'v-else-if="showPlayButton"\n\t\t\t\t\t\tv-tooltip="playTooltip"',
        'v-else-if="showPlayButton"\n\t\t\t\t\t\tclass="eternal-play-action"\n\t\t\t\t\t\tv-tooltip="playTooltip"',
    )

    replace_once(
        FRONTEND / "app/shell/title-bar/action-bar.vue",
        'class="flex border-surface-5 text-sm font-medium',
        'class="eternal-instance-status flex border-surface-5 text-sm font-medium',
    )
    replace_once(
        FRONTEND / "app/shell/title-bar/breadcrumbs.vue",
        'class="size-5 shrink-0 text-primary"\n\t\t\t\t\t\taria-hidden="true"',
        'class="size-5 shrink-0 text-primary"\n'
        "\t\t\t\t\t\t:class=\"{ 'eternal-home-glyph': breadcrumb.id === 'home' }\"\n"
        '\t\t\t\t\t\taria-hidden="true"',
    )
    replace_once(
        FRONTEND / "App.vue",
        '<PlayIcon class="ml-0.5" />',
        '<PlayIcon class="eternal-home-glyph ml-0.5" />',
    )


def mark_content_glass() -> None:
    shared = BASE / "upstream/packages/ui/src/layouts/shared"
    # ContentTable also appears in review dialogs. Style only the tab's instance.
    content = shared / "content-tab/layout.vue"
    replace_once(
        content,
        '<ContentToolbar\n',
        '<ContentToolbar\n\t\t\t\t\t\tclass="eternal-content-toolbar"\n',
    )
    replace_once(
        content,
        '<ContentTable\n\t\t\t\t\t\tv-else\n',
        '<ContentTable\n\t\t\t\t\t\tv-else\n\t\t\t\t\t\tclass="eternal-content-table"\n',
    )
    replace_once(
        shared / "content-tab/components/content-table/header.vue",
        'class="sticky top-0 z-10 grid grid-cols-[var(--content-columns)]',
        'class="eternal-content-table-header sticky top-0 z-10 grid grid-cols-[var(--content-columns)]',
    )
    browse = shared / "browse-tab/components"
    toolbar = browse / "BrowseToolbar.vue"
    replace_once(
        toolbar,
        'class="self-start"',
        'class="eternal-browse-tabs self-start"',
    )
    # The desktop app uses the non-stacked toolbar, which owns both search and sorting.
    replace_once(
        toolbar,
        '<ListToolbar\n\t\t\tv-else\n\t\t\tv-model:search="view.query.value"',
        '<ListToolbar\n\t\t\tv-else\n\t\t\tclass="eternal-browse-toolbar"\n\t\t\tv-model:search="view.query.value"',
    )
    replace_once(
        browse / "results/index.vue",
        '<ProjectCardList v-else :layout="view.layout.value">',
        '<ProjectCardList v-else class="eternal-browse-results" :layout="view.layout.value">',
    )


def mark_library_and_skins() -> None:
    toolbar = LIBRARY / "library-toolbar/index.vue"
    replace_once(
        toolbar,
        '<ListToolbar\n\t\t\tv-if="tabInstances.length > 0"',
        '<ListToolbar\n\t\t\tv-if="tabInstances.length > 0"\n\t\t\tclass="eternal-library-toolbar"',
    )
    replace_once(
        toolbar,
        'v-if="!showingEmptyStateCta"\n\t\t\t\t\ttype="colored"',
        'v-if="!showingEmptyStateCta"\n\t\t\t\t\tclass="eternal-play-action"\n\t\t\t\t\ttype="colored"',
    )
    replace_once(
        FRONTEND / "pages/Skins.vue",
        '@click="openAddSkinFileBrowser"',
        'class="eternal-skin-add-button"\n\t\t\t\t\t@click="openAddSkinFileBrowser"',
    )


def remove_ad_report() -> None:
    path = FRONTEND / "features/settings/system/troubleshooting-settings.vue"
    source = path.read_text(encoding="utf-8")
    # LoaderCircleIcon is also used by the debug ZIP export in 0.25.0.
    for before, after in (
        ("\tCheckIcon,\n", ""),
        ("\tCopyIcon,\n", ""),
        ("\tinjectPageContext,\n", ""),
        ("\tIntlFormatted,\n", ""),
        ("import { openUrl } from '@tauri-apps/plugin-opener'\n", ""),
        ("import { get_ads_debug_state } from '@/helpers/ads.js'\n", ""),
        ("import { useCopyAsPaste } from '@/shared/composables/use-copy-as-paste'\n", ""),
        ("const { addNotification, handleError }", "const { handleError }"),
        ("const { adConsentAvailable } = injectPageContext()\n", ""),
        ("const copyAsPaste = useCopyAsPaste()\n", ""),
        ("const copyingAdDetails = ref(false)\nconst copiedAdDetails = ref(false)\n", ""),
    ):
        if source.count(before) != 1:
            raise RuntimeError(f"Eternal UI polish: missing ad-report marker {before!r}")
        source = source.replace(before, after, 1)
    for start, end in (
        ("\treportAdTitle: {", "\tappCacheTitle: {"),
        ("\nfunction openSupport() {", "</script>"),
        (
            '\t\t<div class="flex flex-col gap-2.5">\n'
            '\t\t\t<h2 class="m-0 text-lg font-semibold text-contrast">\n'
            "\t\t\t\t{{ formatMessage(messages.reportAdTitle) }}",
            '\t\t<div class="flex items-center justify-between gap-4">',
        ),
    ):
        if source.count(start) != 1 or source.count(end) != 1:
            raise RuntimeError(f"Eternal UI polish: ambiguous ad-report section {start!r}")
        begin = source.index(start)
        finish = source.index(end, begin + len(start))
        source = source[:begin] + source[finish:]
    path.write_text(source, encoding="utf-8")


def main() -> None:
    style_game_actions()
    mark_content_glass()
    mark_library_and_skins()
    remove_ad_report()

    # Profile pages teleport badges to the right sidebar. They hide the
    # standard account/friends/news blocks even when that content is empty.
    # Add a route-specific marker; CSS will show BOTH sets of content.
    profile = FRONTEND / "pages/User.vue"
    replace_once(
        profile,
        '<div class="w-full p-2">',
        '<div class="eternal-user-profile-page w-full p-2">',
    )
    print("Eternal: game controls, content glass, skin focus and profile sidebar markers installed.")


if __name__ == "__main__":
    main()
