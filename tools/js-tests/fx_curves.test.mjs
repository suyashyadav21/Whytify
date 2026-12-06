import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { preampGain, peqGuardGain, dbToLinear } = require('../../assets/fx_curves.js');

test('preampGain converts dB to linear and clamps to +-12 dB', () => {
  assert.ok(Math.abs(preampGain(0) - 1) < 1e-9);
  assert.ok(Math.abs(preampGain(6) - dbToLinear(6)) < 1e-9);
  assert.equal(preampGain(20), preampGain(12));
  assert.equal(preampGain(-20), preampGain(-12));
});

test('peqGuardGain leaves net <= 0 dB untouched and attenuates positive boost to prevent clipping', () => {
  assert.equal(peqGuardGain(0, [{ gain: 0 }, { gain: -6 }]), 1);
  assert.equal(peqGuardGain(-6, [{ gain: 6 }]), 1);
  const g = peqGuardGain(3, [{ gain: 6 }, { gain: 3 }]);
  assert.ok(Math.abs(g - Math.pow(10, -12 / 20)) < 1e-9);
  assert.ok(g * preampGain(3) * dbToLinear(9) <= 1 + 1e-9);
});
