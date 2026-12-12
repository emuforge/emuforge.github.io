// Continuous ring-buffered stereo resampler for emuforge forge-wasm cores.
// Served as a same-origin static script so AudioWorklet works under strict CSP without blob: URLs.
'use strict';

class EmuforgeAudioProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.CAP = 32768;
    this.MASK = 32767;
    this.L = new Float32Array(this.CAP);
    this.R = new Float32Array(this.CAP);
    this.writeIdx = 0;
    this.readIdx = 0;
    this.phase = 0;
    this.smoothErr = 0;
    this.primed = false;
    this.srcRate = 48000;
    this.lastL = 0;
    this.lastR = 0;
    this.port.onmessage = (e) => {
      const d = e.data;
      if (!d) return;
      if (d.type === 'clear') {
        this.writeIdx = 0;
        this.readIdx = 0;
        this.phase = 0;
        this.smoothErr = 0;
        this.primed = false;
        this.lastL = 0;
        this.lastR = 0;
        return;
      }
      if (d.rate) this.srcRate = d.rate;
      const pcm = d.pcm;
      if (!pcm) return;
      const frames = pcm.length >> 1;
      for (let i = 0; i < frames; i++) {
        const slot = this.writeIdx & this.MASK;
        this.L[slot] = pcm[i * 2];
        this.R[slot] = pcm[i * 2 + 1];
        this.writeIdx++;
      }
      const target = Math.round(this.srcRate * 0.06);
      if (this.writeIdx - this.readIdx > this.CAP - 2048) {
        this.readIdx = this.writeIdx - target;
        this.phase = 0;
      }
    };
  }

  process(_inputs, outputs) {
    const out = outputs[0];
    if (!out || out.length < 2) return true;
    const outL = out[0];
    const outR = out[1];
    const len = outL.length;
    const target = Math.max(256, Math.round(this.srcRate * 0.06));
    const prime = Math.max(128, Math.round(this.srcRate * 0.032));
    const avail = this.writeIdx - this.readIdx;
    if (!this.primed) {
      if (avail >= prime) {
        this.primed = true;
      } else {
        outL.fill(0);
        outR.fill(0);
        return true;
      }
    }
    const err = Math.max(-1, Math.min(1, (avail - target) / target));
    this.smoothErr += (err - this.smoothErr) * 0.015;
    const step = (this.srcRate / sampleRate) * (1 + this.smoothErr * 0.006);
    for (let i = 0; i < len; i++) {
      if (this.writeIdx - this.readIdx < 2) {
        this.lastL *= 0.985;
        this.lastR *= 0.985;
        outL[i] = this.lastL;
        outR[i] = this.lastR;
      } else {
        const i0 = this.readIdx & this.MASK;
        const i1 = (this.readIdx + 1) & this.MASK;
        const p = this.phase;
        const sL = this.L[i0] + (this.L[i1] - this.L[i0]) * p;
        const sR = this.R[i0] + (this.R[i1] - this.R[i0]) * p;
        this.lastL = sL;
        this.lastR = sR;
        outL[i] = sL;
        outR[i] = sR;
        const nextP = p + step;
        const adv = nextP | 0;
        this.readIdx += adv;
        this.phase = nextP - adv;
      }
    }
    return true;
  }
}

registerProcessor('emuforge-audio-processor', EmuforgeAudioProcessor);
