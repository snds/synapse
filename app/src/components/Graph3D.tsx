import { useEffect, useRef } from "react";
import * as THREE from "three";
import { TrackballControls } from "three/addons/controls/TrackballControls.js";
import type { Graph as GraphData } from "@/generated/Graph";
import { type Filters, type Height, ball, edgeShown, edgeStyle, groupsOf, heightOf, layout, linkedPaths, nodeRadius, visible } from "@/lib/graph";
import { counted } from "@/lib/remedy";

/** The colors the view draws with, as numbers for WebGL (from the page's palette). */
export type Palette3D = {
  node: (i: number) => string;
  edge: (hue: string) => string;
  faded: string;
  label: string;
  grid: string;
  background: string;
};

/** A label over the canvas, in the theme's colors (the classes are Tailwind's, scanned from here). */
const LABEL = "absolute left-0 top-0 max-w-64 truncate rounded border bg-card/90 px-1.5 py-0.5 type-meta text-foreground shadow-sm";
const LABEL_STRONG = `${LABEL} border-foreground/40 font-medium`;

/** How long Flatten and Lift take; none when the system asks for less motion. */
const TWEEN_MS = 650;
const reduceMotion = () => typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
const ease = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);

/** What the view can be asked to do from outside: turn, zoom, and back to the start. */
export type Graph3DHandle = { turn: (dx: number, dy: number) => void; zoom: (f: number) => void; reset: () => void };

/**
 * The graph in 3D (Sean's review, F8), on three.js. The 2D layout is the floor plan; each file is
 * lifted by `height` (its tier, or how recently it changed). Drag to turn, all the way around:
 * over the top and underneath, with no horizon to stop at (Sean, 2026-10-18; a trackball, so "up"
 * turns with the view). Right-drag or shift-drag to pan, scroll to zoom. `flat` eases every file to
 * the floor and the camera to straight down: exactly the 2D map, which then pans and zooms like
 * one. Filters and the selection change what's drawn, never where things are.
 *
 * What's lit, the rest dimmed: the file under a find result's pointer (`preview`) and its links;
 * else the selection and its links; else every file the find box matched (`found`).
 */
export function Graph3D({ data, types, filters, selected, found, preview, onSelect, flat, height, spheres = true, colors, onUnavailable, handle }: {
  data: GraphData;
  types: string[];
  filters: Filters;
  selected?: string;
  /** The files the find box matched. */
  found?: string[];
  /** The file a find result's pointer or focus is on. */
  preview?: string;
  onSelect: (node?: string) => void;
  flat: boolean;
  height: Height;
  /** Draw each group's sphere when lifted (the legend can hide them; the grouping stays). */
  spheres?: boolean;
  colors: Palette3D;
  onUnavailable: () => void;
  handle?: React.RefObject<Graph3DHandle | null>;
}) {
  const host = useRef<HTMLDivElement>(null);
  const labels = useRef<HTMLDivElement>(null);
  // What the effects below share with the scene they built, without rebuilding it.
  const live = useRef<{
    apply: () => void;
    lift: (to: "flat" | "lifted", animate: boolean) => void;
    focus: (path: string) => void;
  } | null>(null);
  const props = useRef({ filters, selected, found, preview, onSelect, flat, height, spheres });
  props.current = { filters, selected, found, preview, onSelect, flat, height, spheres };

  useEffect(() => {
    const el = host.current!;
    const probe = document.createElement("canvas");
    if (!probe.getContext("webgl2") && !probe.getContext("webgl")) {
      onUnavailable();
      return;
    }
    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    } catch {
      onUnavailable();
      return;
    }
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(el.clientWidth, el.clientHeight);
    el.appendChild(renderer.domElement);
    renderer.domElement.style.display = "block";

    const nodes = data.nodes;
    const index = new Map(nodes.map((n, i) => [n.path, i]));
    const at = layout(nodes);
    // The floor plan, centred on the origin: x across, z deep; height is y.
    let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
    for (const p of at.values()) {
      minX = Math.min(minX, p.x); maxX = Math.max(maxX, p.x);
      minY = Math.min(minY, p.y); maxY = Math.max(maxY, p.y);
    }
    const cx = (minX + maxX) / 2, cz = (minY + maxY) / 2;
    const span = Math.max(maxX - minX, maxY - minY, 10);
    const floor = nodes.map((n) => {
      const p = at.get(n.path)!;
      return { x: p.x - cx, z: p.y - cz };
    });
    const now = Date.now() / 1000;

    // Groups (f-graph-spheres): flat, each is its cluster on the map, as before; lifted, its files
    // gather into a ball over the cluster's middle, hubs at the core, inside a faint sphere.
    const groups = groupsOf(nodes).map((g) => {
      const members = [...new Set([...g.hubs, ...g.members])].map((p) => index.get(p)!);
      const mx = members.reduce((a, i) => a + floor[i].x, 0) / members.length;
      const mz = members.reduce((a, i) => a + floor[i].z, 0) / members.length;
      const disc = Math.max(...members.map((i) => Math.hypot(floor[i].x - mx, floor[i].z - mz)), 0.6);
      const r = Math.max(0.8, Math.min(disc, 1.05 * Math.cbrt(members.length)));
      return { ...g, index: members, x: mx, z: mz, r, offsets: ball(members.length, r) };
    });
    const groupOf = new Array<number>(nodes.length);
    groups.forEach((g, gi) => g.index.forEach((i) => (groupOf[i] = gi)));

    type Spot = { x: number; y: number; z: number };
    const flatSpots = (): Spot[] => nodes.map((_, i) => ({ x: floor[i].x, y: 0, z: floor[i].z }));
    // Lifted: each ball rests on the floor, raised by its members' average height (tier or recency).
    const liftedSpots = (by: Height): Spot[] => {
      const out = new Array<Spot>(nodes.length);
      for (const g of groups) {
        const rise = g.index.reduce((a, i) => a + heightOf(nodes[i], by, now), 0) / g.index.length;
        const cy = g.r + rise;
        g.index.forEach((i, k) => {
          const o = g.offsets[k];
          out[i] = { x: g.x + o.x, y: cy + o.y, z: g.z + o.z };
        });
      }
      return out;
    };
    const lifted = (by: Height) => liftedSpots(by).map((p) => p.y);
    let target = props.current.flat ? flatSpots() : liftedSpots(props.current.height);
    let X = target.map((p) => p.x), y = target.map((p) => p.y), Z = target.map((p) => p.z);
    // 0 flat, 1 lifted: how far the spheres have faded in.
    let liftAmount = props.current.flat ? 0 : 1;

    const degree = new Map<string, number>();
    for (const e of data.edges) {
      degree.set(e.source, (degree.get(e.source) ?? 0) + 1);
      degree.set(e.target, (degree.get(e.target) ?? 0) + 1);
    }
    const radius = nodes.map((n) => nodeRadius(degree.get(n.path) ?? 0));

    const scene = new THREE.Scene();
    // Lit from whichever side you look: the key light rides with the camera (added with it below),
    // since the view turns all the way round, underneath included.
    scene.add(new THREE.HemisphereLight(0xffffff, 0x9a9a9a, 2.2));
    const sun = new THREE.DirectionalLight(0xffffff, 1.2);
    // Along the view, a little from above and to the right: a headlight, whichever way the view is turned.
    sun.position.set(0.5, 0.8, 0);
    const ahead = new THREE.Object3D();
    ahead.position.set(0, 0, -1);
    sun.target = ahead;
    const grid = new THREE.GridHelper(span * 1.2, 24, colors.grid, colors.grid);
    (grid.material as THREE.Material).transparent = true;
    (grid.material as THREE.Material).opacity = 0.35;
    grid.position.y = -0.6;
    scene.add(grid);

    // Nodes: one instanced sphere each.
    const sphere = new THREE.SphereGeometry(1, 18, 12);
    const nodeMat = new THREE.MeshLambertMaterial();
    const mesh = new THREE.InstancedMesh(sphere, nodeMat, nodes.length);
    mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    scene.add(mesh);
    const typeColor = nodes.map((n) => new THREE.Color(colors.node(types.indexOf(n.node_type ?? "unknown"))));
    const faded = new THREE.Color(colors.faded);

    // A sphere per group of two or more, tinted by its hub's type (else its first member's), drawn
    // behind the files and never hiding them.
    const shell = new THREE.SphereGeometry(1, 40, 24);
    const SHELL_OPACITY = 0.07, SHELL_HOVER = 0.16;
    const shells = groups.map((g) => {
      const mat = new THREE.MeshLambertMaterial({
        color: typeColor[g.index[0]], transparent: true, opacity: SHELL_OPACITY, depthWrite: false, side: THREE.DoubleSide,
      });
      const m = new THREE.Mesh(shell, mat);
      m.renderOrder = -1;
      m.visible = false;
      scene.add(m);
      return { m, mat };
    });
    let hoverGroup: number | null = null;

    // Edges: typed relations as solid colored lines, text links as thin dashes, so a kind never
    // rests on color alone (the legend says which is which).
    const edges = data.edges.filter((e) => index.has(e.source) && index.has(e.target));
    const kinds = edges.map((e) => edgeStyle(e.kind));
    const build = (arrow: boolean) => {
      const list = edges.map((e, i) => ({ e, i })).filter(({ i }) => kinds[i].arrow === arrow);
      const geo = new THREE.BufferGeometry();
      geo.setAttribute("position", new THREE.BufferAttribute(new Float32Array(list.length * 6), 3));
      geo.setAttribute("color", new THREE.BufferAttribute(new Float32Array(list.length * 6), 3));
      const mat = arrow
        ? new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: 0.85 })
        : new THREE.LineDashedMaterial({ vertexColors: true, transparent: true, opacity: 0.55, dashSize: 0.35, gapSize: 0.25 });
      const lines = new THREE.LineSegments(geo, mat);
      scene.add(lines);
      return { list, geo, lines, mat };
    };
    const solid = build(true);
    const dashed = build(false);
    const edgeColor = kinds.map((k) => new THREE.Color(colors.edge(k.hue)));

    const camera = new THREE.PerspectiveCamera(45, el.clientWidth / Math.max(1, el.clientHeight), 0.1, span * 20);
    camera.add(sun, ahead);
    scene.add(camera);
    const controls = new TrackballControls(camera, renderer.domElement);
    controls.rotateSpeed = 2.4;
    controls.zoomSpeed = 1.1;
    controls.panSpeed = 0.7;
    controls.dynamicDampingFactor = 0.12;
    // The trackball's own A/S/D hold-keys would act while typing in the toolbar's search.
    controls.keys = ["", "", ""];
    controls.minDistance = 2;
    controls.maxDistance = span * 6;
    // Far enough to frame the whole floor plan and the tallest file, at this field of view.
    const framing = () => {
      const top = Math.max(0, ...lifted(props.current.height));
      const reach = Math.hypot(span / 2, top / 2) * 1.15;
      return reach / Math.tan((camera.fov * Math.PI) / 360);
    };
    const angled = (d: number) => new THREE.Vector3(d * 0.5, d * 0.55, d * 0.68).setLength(d);
    // "Up" on screen: the world's up when lifted; north (−z) when flat, looking straight down, so
    // dragging the map moves it across the floor rather than toward the camera.
    const WORLD_UP = new THREE.Vector3(0, 1, 0);
    const MAP_UP = new THREE.Vector3(0, 0, -1);
    const home = () => {
      const d = framing();
      const mid = props.current.flat ? 0 : Math.max(0, ...lifted(props.current.height)) / 2;
      controls.target.set(0, mid, 0);
      camera.up.copy(props.current.flat ? MAP_UP : WORLD_UP);
      if (props.current.flat) camera.position.set(0, d, 0);
      else camera.position.copy(angled(d)).add(controls.target);
      camera.lookAt(controls.target);
    };
    const lockFlat = (on: boolean) => {
      // Flat is a map: straight down, panned and zoomed, not turned.
      controls.noRotate = on;
    };
    lockFlat(props.current.flat);
    home();

    const matrix = new THREE.Matrix4();
    const pos = new THREE.Vector3();
    const scale = new THREE.Vector3();
    const quat = new THREE.Quaternion();
    let near: Set<number> | null = null;
    // Whether `near` is the find box's matches (lit, with their links) rather than one file's links.
    let finding = false;
    let shownNode: boolean[] = nodes.map(() => true);
    let dirty = true;

    const linked = linkedPaths(edges);
    /** Where everything is and how it looks, from the heights, filters and selection. */
    const apply = () => {
      const { filters: f, found: matched, preview } = props.current;
      const sel = preview !== undefined && index.has(preview) ? preview : props.current.selected;
      const s = sel !== undefined ? index.get(sel) : undefined;
      near = null;
      finding = false;
      if (s === undefined && matched?.length) {
        near = new Set(matched.map((p) => index.get(p)).filter((i) => i !== undefined));
        finding = true;
      }
      if (s !== undefined) {
        near = new Set([s]);
        for (const e of edges) {
          if (e.source === sel) near.add(index.get(e.target)!);
          if (e.target === sel) near.add(index.get(e.source)!);
        }
      }
      shownNode = nodes.map((n) => visible(n, f, now, linked));
      nodes.forEach((_, i) => {
        const r = shownNode[i] ? radius[i] * (i === s ? 1.7 : 1) : 0;
        pos.set(X[i], y[i], Z[i]);
        scale.setScalar(r);
        matrix.compose(pos, quat, scale);
        mesh.setMatrixAt(i, matrix);
        mesh.setColorAt(i, near && !near.has(i) ? faded : typeColor[i]);
      });
      mesh.instanceMatrix.needsUpdate = true;
      if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
      for (const set of [solid, dashed]) {
        const p = set.geo.getAttribute("position") as THREE.BufferAttribute;
        const c = set.geo.getAttribute("color") as THREE.BufferAttribute;
        set.list.forEach(({ e, i }, k) => {
          const a = index.get(e.source)!, b = index.get(e.target)!;
          const lit = !near || (finding ? near.has(a) || near.has(b) : e.source === sel || e.target === sel);
          const on = shownNode[a] && shownNode[b] && edgeShown(e.kind, f) && lit;
          // A hidden edge collapses to a point.
          const bb = on ? b : a;
          p.setXYZ(k * 2, X[a], y[a], Z[a]);
          p.setXYZ(k * 2 + 1, X[bb], y[bb], Z[bb]);
          const col = edgeColor[i];
          c.setXYZ(k * 2, col.r, col.g, col.b);
          c.setXYZ(k * 2 + 1, col.r, col.g, col.b);
        });
        p.needsUpdate = true;
        c.needsUpdate = true;
        set.geo.computeBoundingSphere();
        if (set.lines.material instanceof THREE.LineDashedMaterial) set.lines.computeLineDistances();
      }
      // The spheres follow their balls as they form, and fade in with the lift.
      const selGroup = s !== undefined ? groupOf[s] : null;
      groups.forEach((g, gi) => {
        const { m, mat } = shells[gi];
        const any = g.index.some((i) => shownNode[i]);
        m.visible = props.current.spheres && g.index.length > 1 && any && liftAmount > 0.01;
        if (!m.visible) return;
        const cy = g.index.reduce((a, i) => a + y[i], 0) / g.index.length;
        m.position.set(g.x, cy, g.z);
        m.scale.setScalar(g.r + 0.6);
        const lit = gi === hoverGroup || gi === selGroup;
        mat.opacity = (lit ? SHELL_HOVER : SHELL_OPACITY) * liftAmount;
      });
      dirty = true;
    };
    apply();

    // Flatten and Lift: every height eases to its target.
    let tween: { from: Spot[]; lift: number; to: number; start: number } | null = null;
    const lift = (to: "flat" | "lifted", animate: boolean) => {
      target = to === "flat" ? flatSpots() : liftedSpots(props.current.height);
      lockFlat(to === "flat");
      if (!animate || reduceMotion()) {
        X = target.map((p) => p.x);
        y = target.map((p) => p.y);
        Z = target.map((p) => p.z);
        liftAmount = to === "flat" ? 0 : 1;
        home();
        apply();
        return;
      }
      tween = { from: nodes.map((_, i) => ({ x: X[i], y: y[i], z: Z[i] })), lift: liftAmount, to: to === "flat" ? 0 : 1, start: performance.now() };
      camFrom = { pos: camera.position.clone(), target: controls.target.clone(), up: camera.up.clone() };
      const keep = controls.target.clone();
      const d = Math.max(camera.position.distanceTo(controls.target), framing() * 0.4);
      camTo = to === "flat"
        ? { pos: new THREE.Vector3(keep.x, d, keep.z), target: new THREE.Vector3(keep.x, 0, keep.z), up: MAP_UP.clone() }
        : { pos: angled(d).add(keep), target: keep, up: WORLD_UP.clone() };
    };
    type Cam = { pos: THREE.Vector3; target: THREE.Vector3; up: THREE.Vector3 };
    let camFrom: Cam | null = null;
    let camTo: Cam | null = null;

    // Moving to a selection: the camera's target glides to it.
    let glide: { from: THREE.Vector3; to: THREE.Vector3; start: number } | null = null;
    const focus = (path: string) => {
      const i = index.get(path);
      if (i === undefined) return;
      const to = new THREE.Vector3(X[i], y[i], Z[i]);
      if (reduceMotion()) {
        camera.position.add(to.clone().sub(controls.target));
        controls.target.copy(to);
        dirty = true;
        return;
      }
      glide = { from: controls.target.clone(), to, start: performance.now() };
    };
    live.current = { apply, lift, focus };

    // Labels: the selection, its neighbors and what the pointer is over, as text over the canvas.
    let hover: number | null = null;
    const v = new THREE.Vector3();
    const drawLabels = () => {
      const box = labels.current;
      if (!box) return;
      const want: { i: number; strong: boolean }[] = [];
      const { preview, selected: chosen } = props.current;
      const lit = preview !== undefined && index.has(preview) ? preview : chosen;
      const sel = lit !== undefined ? index.get(lit) : undefined;
      if (sel !== undefined) want.push({ i: sel, strong: true });
      if (near) for (const i of [...near].slice(0, finding ? 60 : 40)) if (i !== sel) want.push({ i, strong: false });
      if (hover !== null && hover !== sel && !near?.has(hover)) want.push({ i: hover, strong: true });
      const w = el.clientWidth, h = el.clientHeight;
      // With nothing selected, the files drawn large enough to read get their names, biggest first,
      // as the 2D graph labelled what was close enough.
      if (!near) {
        const focal = h / 2 / Math.tan((camera.fov * Math.PI) / 360);
        const sized: { i: number; px: number }[] = [];
        for (let i = 0; i < nodes.length; i++) {
          if (!shownNode[i] || i === hover) continue;
          v.set(X[i], y[i], Z[i]);
          const dist = v.distanceTo(camera.position);
          const px = (radius[i] * focal) / Math.max(dist, 0.001);
          if (px >= 7) sized.push({ i, px });
        }
        sized.sort((a, b) => b.px - a.px);
        for (const { i } of sized.slice(0, 60)) want.push({ i, strong: false });
      }
      let html = "";
      for (const { i, strong } of want) {
        if (!shownNode[i]) continue;
        v.set(X[i], y[i] + radius[i] * 1.6, Z[i]).project(camera);
        if (v.z > 1) continue;
        const sx = ((v.x + 1) / 2) * w, sy = ((1 - v.y) / 2) * h;
        if (sx < -50 || sx > w + 50 || sy < -20 || sy > h + 20) continue;
        const text = nodes[i].label.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
        html += `<span class="${strong ? LABEL_STRONG : LABEL}" style="transform:translate(${sx.toFixed(1)}px,${sy.toFixed(1)}px) translate(-50%,-100%)">${text}</span>`;
      }
      // The sphere under the pointer says which group it is, its region and its hub.
      if (hoverGroup !== null && hover === null && shells[hoverGroup].m.visible) {
        const g = groups[hoverGroup];
        const m = shells[hoverGroup].m;
        v.set(m.position.x, m.position.y + m.scale.x, m.position.z).project(camera);
        if (v.z <= 1) {
          const sx = ((v.x + 1) / 2) * w, sy = ((1 - v.y) / 2) * h;
          const hub = g.hubs[0] !== undefined ? nodes[index.get(g.hubs[0])!].label : null;
          const words = [g.name, g.name !== g.region ? `in ${g.region}` : null, counted(g.members.length, "file"), hub ? `hub: ${hub}` : null]
            .filter(Boolean).join(" · ");
          const text = words.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
          html += `<span class="${LABEL_STRONG}" style="transform:translate(${sx.toFixed(1)}px,${sy.toFixed(1)}px) translate(-50%,-100%)">${text}</span>`;
        }
      }
      box.innerHTML = html; // nosemgrep: insecure-document-method, insecure-innerhtml (every label is escaped above; class names are constants and positions are numbers)
    };

    // Picking: a press that doesn't drag is a click.
    const raycaster = new THREE.Raycaster();
    const pointer = new THREE.Vector2();
    const pick = (ev: PointerEvent): number | null => {
      const r = renderer.domElement.getBoundingClientRect();
      pointer.set(((ev.clientX - r.left) / r.width) * 2 - 1, -((ev.clientY - r.top) / r.height) * 2 + 1);
      raycaster.setFromCamera(pointer, camera);
      const hit = raycaster.intersectObject(mesh, false).find((x) => x.instanceId !== undefined && shownNode[x.instanceId]);
      return hit?.instanceId ?? null;
    };
    /** The front-most sphere under the pointer, after `pick` set the ray. */
    const pickGroup = (): number | null => {
      const live = shells.map((x) => x.m).filter((m) => m.visible);
      if (live.length === 0) return null;
      const hit = raycaster.intersectObjects(live, false)[0];
      return hit ? shells.findIndex((x) => x.m === hit.object) : null;
    };
    let down: { x: number; y: number } | null = null;
    const onDown = (ev: PointerEvent) => { down = { x: ev.clientX, y: ev.clientY }; };
    // Shift-drag pans, as right-drag does. Set before the trackball reads the press (capture).
    const onDownFirst = (ev: PointerEvent) => {
      controls.mouseButtons.LEFT = ev.shiftKey ? THREE.MOUSE.PAN : THREE.MOUSE.ROTATE;
    };
    const onUp = (ev: PointerEvent) => {
      if (!down || ev.button !== 0) return;
      const moved = Math.hypot(ev.clientX - down.x, ev.clientY - down.y);
      down = null;
      if (moved > 4) return;
      const i = pick(ev);
      props.current.onSelect(i === null ? undefined : nodes[i].path);
    };
    let moveQueued = false;
    const onMove = (ev: PointerEvent) => {
      if (moveQueued) return;
      moveQueued = true;
      requestAnimationFrame(() => {
        moveQueued = false;
        const i = pick(ev);
        const gi = i === null ? pickGroup() : null;
        if (i !== hover || gi !== hoverGroup) {
          hover = i;
          hoverGroup = gi;
          renderer.domElement.style.cursor = i === null ? "" : "pointer";
          apply();
        }
      });
    };
    renderer.domElement.addEventListener("pointerdown", onDownFirst, { capture: true });
    renderer.domElement.addEventListener("pointerdown", onDown);
    renderer.domElement.addEventListener("pointerup", onUp);
    renderer.domElement.addEventListener("pointermove", onMove);
    controls.addEventListener("change", () => { dirty = true; });

    // The keyboard: arrows turn (or pan, when flat), + and − zoom, Home goes back to the start.
    // Turning is free like the drag: around the view's own vertical, then its horizontal, with
    // "up" turning along, so holding an arrow goes over the top and round again.
    const turnBy = new THREE.Quaternion();
    const axis = new THREE.Vector3();
    const turn = (dx: number, dy: number) => {
      const offset = camera.position.clone().sub(controls.target);
      if (props.current.flat) {
        controls.target.x += dx * span * 0.002;
        controls.target.z += dy * span * 0.002;
        camera.position.x += dx * span * 0.002;
        camera.position.z += dy * span * 0.002;
      } else {
        turnBy.setFromAxisAngle(axis.copy(camera.up).normalize(), (-dx * Math.PI) / 180);
        offset.applyQuaternion(turnBy);
        turnBy.setFromAxisAngle(axis.crossVectors(offset, camera.up).normalize(), (dy * Math.PI) / 180);
        offset.applyQuaternion(turnBy);
        camera.up.applyQuaternion(turnBy).normalize();
        camera.position.copy(controls.target).add(offset);
      }
      camera.lookAt(controls.target);
      dirty = true;
    };
    const zoom = (f: number) => {
      const offset = camera.position.clone().sub(controls.target).multiplyScalar(f);
      const d = Math.min(controls.maxDistance, Math.max(controls.minDistance, offset.length()));
      camera.position.copy(controls.target).add(offset.setLength(d));
      dirty = true;
    };
    if (handle) handle.current = { turn, zoom, reset: () => { home(); dirty = true; } };

    const resize = new ResizeObserver(() => {
      const w = el.clientWidth, h = Math.max(1, el.clientHeight);
      renderer.setSize(w, h);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      controls.handleResize();
      dirty = true;
    });
    resize.observe(el);

    let frame = 0;
    const loop = (t: number) => {
      frame = requestAnimationFrame(loop);
      if (tween) {
        const k = Math.min(1, (t - tween.start) / TWEEN_MS);
        const e = ease(k);
        X = tween.from.map((f, i) => f.x + (target[i].x - f.x) * e);
        y = tween.from.map((f, i) => f.y + (target[i].y - f.y) * e);
        Z = tween.from.map((f, i) => f.z + (target[i].z - f.z) * e);
        liftAmount = tween.lift + (tween.to - tween.lift) * e;
        if (camFrom && camTo) {
          camera.position.lerpVectors(camFrom.pos, camTo.pos, e);
          controls.target.lerpVectors(camFrom.target, camTo.target, e);
          camera.up.lerpVectors(camFrom.up, camTo.up, e).normalize();
        }
        apply();
        if (k >= 1) tween = camFrom = camTo = null;
      }
      if (glide) {
        const k = Math.min(1, (t - glide.start) / 450);
        const next = new THREE.Vector3().lerpVectors(glide.from, glide.to, ease(k));
        camera.position.add(next.clone().sub(controls.target));
        controls.target.copy(next);
        dirty = true;
        if (k >= 1) glide = null;
      }
      controls.update();
      if (!dirty) return;
      dirty = false;
      renderer.render(scene, camera);
      drawLabels();
    };
    frame = requestAnimationFrame(loop);

    return () => {
      cancelAnimationFrame(frame);
      resize.disconnect();
      renderer.domElement.removeEventListener("pointerdown", onDownFirst, { capture: true });
      renderer.domElement.removeEventListener("pointerdown", onDown);
      renderer.domElement.removeEventListener("pointerup", onUp);
      renderer.domElement.removeEventListener("pointermove", onMove);
      controls.dispose();
      sphere.dispose();
      nodeMat.dispose();
      shell.dispose();
      for (const x of shells) x.mat.dispose();
      for (const set of [solid, dashed]) {
        set.geo.dispose();
        set.mat.dispose();
      }
      grid.geometry.dispose();
      (grid.material as THREE.Material).dispose();
      renderer.dispose();
      renderer.domElement.remove();
      live.current = null;
      if (handle) handle.current = null;
    };
    // The scene is rebuilt only for new data, types or colors; the rest updates in place.
  }, [data, types, colors, onUnavailable, handle]);

  useEffect(() => {
    live.current?.apply();
  }, [filters, selected, found, preview, spheres]);

  useEffect(() => {
    if (selected) live.current?.focus(selected);
  }, [selected]);

  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    live.current?.lift(flat ? "flat" : "lifted", true);
  }, [flat, height]);

  return (
    <div className="absolute inset-0">
      <div ref={host} className="absolute inset-0" />
      <div ref={labels} aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden" />
    </div>
  );
}
