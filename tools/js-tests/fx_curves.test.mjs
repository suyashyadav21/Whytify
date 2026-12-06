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

test('fx.js applies parametric band filter type changes onto BiquadFilterNode', async () => {
  const mkParam = (v) => ({ value: v, setTargetAtTime(val) { this.value = val; } });
  const peqNodes = [];
  const mkNode = () => ({
    type: 'peaking',
    frequency: mkParam(1000),
    Q: mkParam(1.4),
    gain: mkParam(0),
    connect() {},
    disconnect() {},
    curve: null,
    fftSize: 2048,
    normalize: true,
    getFloatTimeDomainData() {},
    getByteFrequencyData() {},
  });
  class FakeAudioContext {
    constructor() { this.currentTime = 0; this.state = 'running'; this.sampleRate = 48000; this.destination = mkNode(); }
    createMediaElementSource() { return mkNode(); }
    createBiquadFilter() { const n = mkNode(); peqNodes.push(n); return n; }
    createGain() { return mkNode(); }
    createConvolver() { return mkNode(); }
    createAnalyser() { return mkNode(); }
    createWaveShaper() { return mkNode(); }
    addEventListener() {}
    resume() { return Promise.resolve(); }
  }
  const origWindow = globalThis.window;
  globalThis.window = {
    AudioContext: FakeAudioContext,
    owAudio: { el: { paused: true, playbackRate: 1, defaultPlaybackRate: 1, addEventListener() {}, removeEventListener() {} }, send() {} },
    owFxCurves: require('../../assets/fx_curves.js'),
  };
  try {
    delete require.cache[require.resolve('../../assets/fx.js')];
    require('../../assets/fx.js');
    globalThis.window.owFx.apply({
      c: 'fx', speed: 1, pitch: 0, shift: 0, linked: false, reverb: 'off', mix: 0.3, bass: 0,
      eq: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], eqMode: 'parametric', peqPreamp: 0,
      peqBands: [{ type: 'lowshelf', freq: 120, gain: 4, q: 1.0 }], drive: 0, level: false, fade: 0,
    });
    await new Promise((r) => setTimeout(r, 10));
    // peqNodes layout: 1 bass + 10 graphic eq + 8 peq -> index 11 is peq[0]
    assert.equal(peqNodes[11].type, 'lowshelf');
    globalThis.window.owFx.apply({
      c: 'fx', speed: 1, pitch: 0, shift: 0, linked: false, reverb: 'off', mix: 0.3, bass: 0,
      eq: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], eqMode: 'parametric', peqPreamp: 0,
      peqBands: [{ type: 'highshelf', freq: 8000, gain: 4, q: 1.0 }], drive: 0, level: false, fade: 0,
    });
    await new Promise((r) => setTimeout(r, 10));
    assert.equal(peqNodes[11].type, 'highshelf');
  } finally {
    globalThis.window = origWindow;
  }
});
