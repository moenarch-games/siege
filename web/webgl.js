// Draws the game where a browser has no WebGPU: render-engine's WebGL 2 mirror owns the scene,
// and the HUD is painted on a canvas over it. The wasm calls these (src/gpu/webgl.rs); the
// engine's JavaScript and Three.js load only when it does.
let lane;

export async function start(canvas) {
  const hud = document.createElement("canvas");
  hud.style.pointerEvents = "none";
  hud.setAttribute("aria-hidden", "true");
  const [three, engine, world, particles] = await Promise.all([
    import("./three/build/three.module.js"),
    import("./packages/three-lighting/dist/index.js"),
    import("./packages/three-lighting/dist/world-mirror.js"),
    import("./packages/three-lighting/dist/particles.js"),
    document.fonts.load('600 18px "Barlow Semi Condensed"'),
  ]);
  const renderer = new three.WebGLRenderer({ canvas, powerPreference: "high-performance" });
  if (!renderer.extensions.has("EXT_color_buffer_float")) {
    throw new Error("render-engine requires WebGL 2 with floating-point render targets");
  }
  const mirror = new world.WorldMirror({ renderer });
  const scene = new three.Scene();
  scene.add(mirror.root);
  lane = {
    three, engine, world, particles, renderer, mirror, scene,
    luts: await engine.loadToneMappingLuts(),
    hud: hud.getContext("2d"),
    camera: new three.PerspectiveCamera(),
    emitters: [],
  };
  canvas.after(hud);
}

/** Whether something is still missing from the first picture. */
export function is_warming_up() {
  return !lane.complete;
}

/** Whether the processor draws, for want of a graphics card. */
export function is_software() {
  const gl = lane.renderer.getContext();
  const said = gl.getExtension("WEBGL_debug_renderer_info");
  const name = gl.getParameter(said ? said.UNMASKED_RENDERER_WEBGL : gl.RENDERER);
  return /swiftshader|llvmpipe|softpipe|software|basic render/i.test(name);
}

/** From now on every frame waits for all it shows: there are too few for anything to come later. */
export function hurry() {
  lane.slow = true;
}

/** The picture soft particles are cut out by: `side`'s square of RGBA texels. */
export function puff(side, pixels) {
  const { three } = lane;
  lane.puff = new three.DataTexture(pixels.slice(), side, side);
  lane.puff.colorSpace = three.SRGBColorSpace;
  lane.puff.minFilter = three.LinearMipmapLinearFilter;
  lane.puff.magFilter = three.LinearFilter;
  lane.puff.generateMipmaps = true;
  lane.puff.needsUpdate = true;
}

export function add_emitter(description) {
  const { soft, ...said } = JSON.parse(description);
  const texture = soft ? { texture: lane.puff, mapping: "modulate", flipbook: null } : null;
  const emitter = new lane.particles.ParticleEmitter({ ...said, texture });
  lane.scene.add(emitter);
  return lane.emitters.push(emitter) - 1;
}

export function burst(id, count, transform) {
  lane.emitters[id].burst(count, new lane.three.Matrix4().fromArray(transform));
}

export function draw(commands, data, items, width, height, steps, dt) {
  const { renderer, mirror, camera, world, engine, scene } = lane;
  if (renderer.domElement.width !== width || renderer.domElement.height !== height) {
    renderer.setSize(width, height, false);
  }
  mirror.apply({ commands, data });
  const first = !lane.complete;
  lane.lighting ??= new engine.Lighting(lane.luts, world.sceneLightingOptions(mirror.scene));
  const { lighting } = lane;
  world.sceneCamera(camera, mirror.scene, width / height);
  lane.warm ??= mirror.warm(lighting, camera);
  let { pending } = mirror.prepare(lighting, camera, height);
  if (!lane.complete) {
    // The page keeps its loading note until everything there is can be drawn; what comes later is
    // drawn as soon as it can be.
    if (pending > 0) return;
    lane.complete = true;
  }
  for (let more = 0; lane.slow && pending > 0 && more < 16; more++) {
    ({ pending } = mirror.prepare(lighting, camera, height));
  }
  for (let step = 0; step < steps; step++) {
    for (const emitter of lane.emitters) emitter.step(dt);
  }
  // The first frame compiles the particles' shaders; later ones skip quiet emitters.
  for (const emitter of lane.emitters) emitter.visible = first || emitter.aliveCount > 0;
  lighting.render(renderer, scene, camera, null, width, height);
  paint(lane.hud, items, width, height);
}

// Linear light to a CSS channel.
function srgb(value) {
  return Math.round(255 * (value <= 0.0031308 ? 12.92 * value : 1.055 * value ** (1 / 2.4) - 0.055));
}

let painted = new Float32Array();

/** Paints ten floats an item: tag, x, y, width, height, radius, r, g, b, a. */
function paint(ctx, items, width, height) {
  const { canvas } = ctx;
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  } else if (painted.length === items.length && painted.every((value, i) => value === items[i])) {
    return;
  }
  painted = items.slice();
  ctx.clearRect(0, 0, width, height);
  for (let i = 0; i < items.length; i += 10) {
    const [tag, x, y, w, h, radius, r, g, b, a] = items.subarray(i, i + 10);
    ctx.fillStyle = `rgb(${srgb(r)} ${srgb(g)} ${srgb(b)} / ${a})`;
    if (tag < 0) {
      ctx.font = `600 ${w}px "Barlow Semi Condensed"`;
      ctx.fillText(String.fromCodePoint(-tag), x, y);
    } else {
      ctx.beginPath();
      ctx.roundRect(x, y, w, h, radius);
      ctx.fill();
    }
  }
}
