class_name Tone

const SAMPLES_PER_SECOND := 22050
const FULL_SCALE := 32767
const BYTES_PER_SAMPLE := 2
const RISE_SECONDS := 0.003
const FADE_SECONDS := 0.015
const HIGHEST_OVERTONE := 4000.0
const FORMANT_WIDTH := 180.0
const BAR_OVERTONES: Dictionary[float, float] = {1.0: 1.0, 3.9: 0.22, 9.2: 0.05}


static func struck(notes: Dictionary[float, float], ring: float, loudness: float) -> AudioStreamWAV:
	var last_start: float = notes.keys().max()
	var samples := silence(last_start + ring)
	for start in notes:
		strike(samples, start, notes[start], ring)
	return recording(samples, loudness)


static func strike(samples: PackedFloat32Array, start: float, pitch: float, ring: float) -> void:
	var first := int(start * SAMPLES_PER_SECOND)
	for overtone in BAR_OVERTONES:
		var turn := TAU * pitch * overtone / SAMPLES_PER_SECOND
		var fade := exp(-5.0 * sqrt(overtone) / (ring * SAMPLES_PER_SECOND))
		var strength := BAR_OVERTONES[overtone]
		for place in int(ring * SAMPLES_PER_SECOND):
			samples[first + place] += strength * sin(turn * place)
			strength *= fade


static func spoken(
	pitch: float, formants: Array[float], seconds: float, loudness: float
) -> AudioStreamWAV:
	var wave := voiced_wave(pitch, formants)
	var samples := silence(seconds)
	for place in samples.size():
		samples[place] = wave[place % wave.size()]
	return recording(samples, loudness)


static func voiced_wave(pitch: float, formants: Array[float]) -> PackedFloat32Array:
	var wave := silence(1 / pitch)
	for overtone in range(1, int(HIGHEST_OVERTONE / pitch) + 1):
		var strength := 0.0
		for formant in formants:
			strength += 1 / (1 + pow((overtone * pitch - formant) / FORMANT_WIDTH, 2))
		for place in wave.size():
			wave[place] += strength / sqrt(overtone) * sin(TAU * overtone * place / wave.size())
	return wave


static func silence(seconds: float) -> PackedFloat32Array:
	var samples := PackedFloat32Array()
	samples.resize(roundi(seconds * SAMPLES_PER_SECOND))
	return samples


static func recording(samples: PackedFloat32Array, loudness: float) -> AudioStreamWAV:
	smooth_ends(samples)
	var peak := 0.0
	for sample in samples:
		peak = maxf(peak, absf(sample))
	var data := PackedByteArray()
	data.resize(samples.size() * BYTES_PER_SAMPLE)
	for place in samples.size():
		data.encode_s16(place * BYTES_PER_SAMPLE, roundi(samples[place] / peak * loudness * FULL_SCALE))
	var stream := AudioStreamWAV.new()
	stream.format = AudioStreamWAV.FORMAT_16_BITS
	stream.mix_rate = SAMPLES_PER_SECOND
	stream.data = data
	return stream


static func smooth_ends(samples: PackedFloat32Array) -> void:
	var last := samples.size() - 1
	for place in int(RISE_SECONDS * SAMPLES_PER_SECOND):
		samples[place] *= place / (RISE_SECONDS * SAMPLES_PER_SECOND)
	for place in int(FADE_SECONDS * SAMPLES_PER_SECOND):
		samples[last - place] *= place / (FADE_SECONDS * SAMPLES_PER_SECOND)
