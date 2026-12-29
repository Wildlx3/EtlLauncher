import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const html = readFileSync(new URL('../installer-sakura/ui/index.html', import.meta.url), 'utf8')
const workflow = readFileSync(new URL('../.github/workflows/build.yml', import.meta.url), 'utf8')

test('Sakura installer HTML enforces strict offline CSP and config placeholder', () => {
	assert.match(html, /Content-Security-Policy/i)
	assert.match(html, /default-src 'none'/)
	assert.match(html, /img-src data:/)
	assert.ok(html.includes('__ETERNAL_INSTALLER_CONFIG__'))
	assert.ok(html.includes('btnClassic'))
	assert.ok(html.includes('chkNotice'))
})

test('workflow exposes modular installer_mode selector with sakura, nsis and both options', () => {
	assert.match(workflow, /installer_mode:/)
	assert.match(workflow, /- sakura/)
	assert.match(workflow, /- nsis/)
	assert.match(workflow, /- both/)
})
