// Run after installing the pinned Modrinth dependencies. Use the actual Vue
// watchers, with a minimal window and no animation on theme changes.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createRequire, registerHooks } from 'node:module'

const root = new URL('../upstream/', import.meta.url)
const { nextTick } = createRequire(new URL('package.json', root))('vue')
const index = readFileSync(new URL('apps/app-frontend/index.html', root), 'utf8')
const classes = new Set(index.match(/<html [^>]*class="([^"]+)"/)[1].split(/\s+/))
const storage = new Map()
const media = {
	matches: true,
	addEventListener(event, listener) {
		assert.equal(event, 'change')
		this.change = listener
	},
}
globalThis.document = {
	documentElement: {
		classList: {
			contains: (name) => classes.has(name),
			add: (name) => classes.add(name),
			remove: (name) => classes.delete(name),
		},
	},
}
globalThis.window = {
	localStorage: {
		getItem: (key) => storage.get(key) ?? null,
		setItem: (key, value) => storage.set(key, value),
	},
	matchMedia: () => media,
}

registerHooks({
	resolve(specifier, context, next) {
		if (specifier !== '@modrinth/ui') return next(specifier, context)
		return {
			shortCircuit: true,
			url: 'data:text/javascript,export function prepareThemeColorTransition() {}',
		}
	},
})
const { useTheme, rememberEternalThemeChoice, resolveEternalPreferredTheme } =
	await import(new URL('apps/app-frontend/src/composables/use-theme.ts', root))

const theme = useTheme()
async function checkActive(mode) {
	await nextTick()
	assert.equal(theme.active, mode)
	assert.deepEqual([...classes].sort(), mode === 'sakura' ? ['dark-mode', 'sakura-mode'] : [mode + '-mode'])
}

await checkActive('sakura')
assert.equal(resolveEternalPreferredTheme('oled'), 'sakura')
for (const mode of ['oled', 'sakura']) {
	rememberEternalThemeChoice(mode)
	theme.applyAccountAppearance({ auto: false, theme: 'oled' })
	await checkActive(mode)
	rememberEternalThemeChoice('light')
	theme.applyAccountAppearance({ auto: false, theme: 'light' })
	await checkActive('light')
	rememberEternalThemeChoice('system')
	theme.applyAccountAppearance({ auto: true, theme: 'oled' })
	await checkActive(mode)
	media.change({ matches: false })
	await checkActive('light')
	media.change({ matches: true })
	await checkActive(mode)
	assert.equal(resolveEternalPreferredTheme('oled'), mode)
}
console.log('Sakura, OLED, Luz y Sistema conservan la selección al sincronizarse.')
