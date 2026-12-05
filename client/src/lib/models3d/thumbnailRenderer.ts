import * as THREE from 'three';

const thumbCache = new Map<string, string>();
let sharedRenderer: THREE.WebGLRenderer | null = null;
let sharedScene: THREE.Scene | null = null;
let sharedCamera: THREE.PerspectiveCamera | null = null;
let webglUnavailable = false;

function ensureRenderer(): boolean {
  if (webglUnavailable) return false;
  if (sharedRenderer && sharedScene && sharedCamera) return true;
  if (typeof document === 'undefined') return false;

  try {
    const canvas = document.createElement('canvas');
    canvas.width = 160;
    canvas.height = 160;
    const renderer = new THREE.WebGLRenderer({
      canvas,
      alpha: true,
      antialias: true,
      preserveDrawingBuffer: true,
    });
    renderer.setSize(160, 160, false);
    renderer.setPixelRatio(1);
    renderer.setClearColor(0x000000, 0);

    const scene = new THREE.Scene();
    const amb = new THREE.AmbientLight(0xffffff, 0.85);
    const hemi = new THREE.HemisphereLight(0xfef3c7, 0x1e293b, 0.7);
    const key = new THREE.DirectionalLight(0xffffff, 1.35);
    key.position.set(4, 7, 5);
    const rim = new THREE.DirectionalLight(0x93c5fd, 0.65);
    rim.position.set(-5, 4, -4);
    scene.add(amb, hemi, key, rim);

    const camera = new THREE.PerspectiveCamera(34, 1, 0.1, 100);
    sharedRenderer = renderer;
    sharedScene = scene;
    sharedCamera = camera;
    return true;
  } catch {
    webglUnavailable = true;
    return false;
  }
}

function render2DFallbackThumbnail(label: string, colorHex: string): string {
  if (typeof document === 'undefined') return '';
  const canvas = document.createElement('canvas');
  canvas.width = 160;
  canvas.height = 160;
  const ctx = canvas.getContext('2d');
  if (!ctx) return '';
  ctx.fillStyle = '#0f172a';
  ctx.fillRect(0, 0, 160, 160);
  const grad = ctx.createRadialGradient(80, 66, 12, 80, 80, 62);
  grad.addColorStop(0, colorHex);
  grad.addColorStop(1, '#1e293b');
  ctx.fillStyle = grad;
  ctx.beginPath();
  ctx.arc(80, 76, 48, 0, Math.PI * 2);
  ctx.fill();
  ctx.strokeStyle = '#e2e8f0';
  ctx.lineWidth = 3;
  ctx.stroke();
  ctx.fillStyle = '#f8fafc';
  ctx.font = 'bold 28px system-ui, sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(label.slice(0, 2).toUpperCase(), 80, 78);
  return canvas.toDataURL('image/png');
}

export function disposeGroupResources(group: THREE.Object3D): void {
  group.traverse((obj) => {
    if (obj instanceof THREE.Mesh) {
      obj.geometry?.dispose();
      if (Array.isArray(obj.material)) {
        for (const m of obj.material) m.dispose();
      } else {
        obj.material?.dispose();
      }
    }
  });
}

export function renderModelThumbnail(
  cacheKey: string,
  buildFn: () => THREE.Group,
  fallbackLabel = '3D',
  fallbackColor = '#64748b'
): string {
  const existing = thumbCache.get(cacheKey);
  if (existing) return existing;

  if (!ensureRenderer() || !sharedRenderer || !sharedScene || !sharedCamera) {
    const fb = render2DFallbackThumbnail(fallbackLabel, fallbackColor);
    if (fb) thumbCache.set(cacheKey, fb);
    return fb;
  }

  const group = buildFn();
  sharedScene.add(group);

  try {
    const box = new THREE.Box3().setFromObject(group);
    const center = new THREE.Vector3();
    const size = new THREE.Vector3();
    box.getCenter(center);
    box.getSize(size);
    const maxDim = Math.max(size.x, size.y, size.z, 0.8);
    const dist = maxDim * 2.15;

    sharedCamera.position.set(
      center.x + dist * 0.45,
      center.y + dist * 0.42,
      center.z + dist * 0.92
    );
    sharedCamera.lookAt(center.x, center.y + size.y * 0.03, center.z);
    sharedCamera.updateProjectionMatrix();

    sharedRenderer.render(sharedScene, sharedCamera);
    const dataUrl = sharedRenderer.domElement.toDataURL('image/png');
    thumbCache.set(cacheKey, dataUrl);
    return dataUrl;
  } catch {
    const fb = render2DFallbackThumbnail(fallbackLabel, fallbackColor);
    if (fb) thumbCache.set(cacheKey, fb);
    return fb;
  } finally {
    sharedScene.remove(group);
    disposeGroupResources(group);
  }
}
