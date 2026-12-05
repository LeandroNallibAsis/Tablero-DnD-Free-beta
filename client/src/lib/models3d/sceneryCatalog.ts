import * as THREE from 'three';
import type { TokenLayer } from '../protocol';

export type SceneryGroup = 'environment' | 'objects' | 'structures';

export interface ScenerySpec {
  id: string;
  name: string;
  group: SceneryGroup;
  defaultLayer: TokenLayer;
  gridW: number;
  gridH: number;
  lightFeet: number;
  lightColor: string;
  primaryColor: string;
  accentColor: string;
  kind:
    | 'flowers'
    | 'grass'
    | 'rock_pile'
    | 'tree_round'
    | 'tree_twisted'
    | 'tree_birch'
    | 'tree_dead'
    | 'tree_pine'
    | 'tree_willow'
    | 'tree_swamp'
    | 'bush'
    | 'fern'
    | 'log'
    | 'stump'
    | 'crystal'
    | 'stalagmite'
    | 'mushrooms'
    | 'campfire'
    | 'pond'
    | 'torch'
    | 'brazier'
    | 'candelabra'
    | 'chest'
    | 'barrel'
    | 'crate'
    | 'table'
    | 'round_table'
    | 'chair'
    | 'bookshelf'
    | 'bed'
    | 'altar'
    | 'throne'
    | 'statue'
    | 'cart'
    | 'well'
    | 'portal'
    | 'cage'
    | 'anvil'
    | 'cauldron'
    | 'weapon_rack'
    | 'sarcophagus'
    | 'tent'
    | 'wall'
    | 'wall_door'
    | 'wall_window'
    | 'wall_corner'
    | 'pillar'
    | 'arch'
    | 'stairs'
    | 'bridge'
    | 'gate'
    | 'tower'
    | 'platform'
    | 'roof';
}

export const SCENERY_CATALOG: ScenerySpec[] = [
  // Entorno (31)
  { id: 'env_flowers', name: 'Flores', group: 'environment', defaultLayer: 'environment', gridW: 1, gridH: 1, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#dc2626', accentColor: '#16a34a', kind: 'flowers' },
  { id: 'env_grass', name: 'Hierba', group: 'environment', defaultLayer: 'environment', gridW: 1, gridH: 1, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#4d7c0f', accentColor: '#65a30d', kind: 'grass' },
  { id: 'env_rocks', name: 'Montón de rocas', group: 'environment', defaultLayer: 'environment', gridW: 1.4, gridH: 1.4, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#78716c', accentColor: '#57534e', kind: 'rock_pile' },
  { id: 'env_tree', name: 'Árbol', group: 'environment', defaultLayer: 'environment', gridW: 2, gridH: 2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#4d7c0f', accentColor: '#713f12', kind: 'tree_round' },
  { id: 'env_tree_twisted', name: 'Árbol retorcido', group: 'environment', defaultLayer: 'environment', gridW: 2, gridH: 2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#3f6212', accentColor: '#78350f', kind: 'tree_twisted' },
  { id: 'env_birch', name: 'Abedul', group: 'environment', defaultLayer: 'environment', gridW: 2, gridH: 2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#84cc16', accentColor: '#e2e8f0', kind: 'tree_birch' },
  { id: 'env_birch_dead', name: 'Abedul muerto', group: 'environment', defaultLayer: 'environment', gridW: 1.5, gridH: 1.5, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#d6d3d1', accentColor: '#78716c', kind: 'tree_dead' },
  { id: 'env_pine', name: 'Pino', group: 'environment', defaultLayer: 'environment', gridW: 2, gridH: 2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#166534', accentColor: '#78350f', kind: 'tree_pine' },
  { id: 'env_pine_dead', name: 'Pino muerto', group: 'environment', defaultLayer: 'environment', gridW: 1.4, gridH: 1.4, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#78350f', accentColor: '#57534e', kind: 'tree_dead' },
  { id: 'env_pine_poly', name: 'Pino poligonal', group: 'environment', defaultLayer: 'environment', gridW: 1.8, gridH: 1.8, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#15803d', accentColor: '#854d0e', kind: 'tree_pine' },
  { id: 'env_willow', name: 'Sauce', group: 'environment', defaultLayer: 'environment', gridW: 2.2, gridH: 2.2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#65a30d', accentColor: '#713f12', kind: 'tree_willow' },
  { id: 'env_tree_oak', name: 'Árbol roble', group: 'environment', defaultLayer: 'environment', gridW: 2, gridH: 2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#365314', accentColor: '#78350f', kind: 'tree_round' },
  { id: 'env_tree_round', name: 'Árbol redondeado', group: 'environment', defaultLayer: 'environment', gridW: 2, gridH: 2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#4d7c0f', accentColor: '#854d0e', kind: 'tree_round' },
  { id: 'env_tree_swamp', name: 'Árbol de pantano', group: 'environment', defaultLayer: 'environment', gridW: 2, gridH: 2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#3f6212', accentColor: '#44403c', kind: 'tree_swamp' },
  { id: 'env_tree_dead', name: 'Árbol muerto', group: 'environment', defaultLayer: 'environment', gridW: 1.5, gridH: 1.5, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#57534e', accentColor: '#44403c', kind: 'tree_dead' },
  { id: 'env_tree_leafy', name: 'Árbol frondoso', group: 'environment', defaultLayer: 'environment', gridW: 2.2, gridH: 2.2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#22c55e', accentColor: '#78350f', kind: 'tree_round' },
  { id: 'env_plant', name: 'Planta', group: 'environment', defaultLayer: 'environment', gridW: 1, gridH: 1, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#16a34a', accentColor: '#15803d', kind: 'fern' },
  { id: 'env_bush', name: 'Arbusto', group: 'environment', defaultLayer: 'environment', gridW: 1.2, gridH: 1.2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#14532d', accentColor: '#166534', kind: 'bush' },
  { id: 'env_bush_leafy', name: 'Arbusto con hojas', group: 'environment', defaultLayer: 'environment', gridW: 1.2, gridH: 1.2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#65a30d', accentColor: '#3f6212', kind: 'bush' },
  { id: 'env_fern', name: 'Helecho', group: 'environment', defaultLayer: 'environment', gridW: 1, gridH: 1, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#4d7c0f', accentColor: '#365314', kind: 'fern' },
  { id: 'env_fern_leafy', name: 'Helecho con hojas', group: 'environment', defaultLayer: 'environment', gridW: 1.2, gridH: 1.2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#22c55e', accentColor: '#15803d', kind: 'fern' },
  { id: 'env_log', name: 'Tronco caído', group: 'environment', defaultLayer: 'environment', gridW: 1.8, gridH: 1, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#78350f', accentColor: '#4d7c0f', kind: 'log' },
  { id: 'env_stump', name: 'Tocón', group: 'environment', defaultLayer: 'environment', gridW: 1, gridH: 1, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#78350f', accentColor: '#d97706', kind: 'stump' },
  { id: 'env_moss_rock', name: 'Roca musgosa', group: 'environment', defaultLayer: 'environment', gridW: 1.4, gridH: 1.4, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#64748b', accentColor: '#4d7c0f', kind: 'rock_pile' },
  { id: 'env_boulder', name: 'Peñasco alto', group: 'environment', defaultLayer: 'environment', gridW: 2, gridH: 2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#57534e', accentColor: '#a8a29e', kind: 'rock_pile' },
  { id: 'env_crystals', name: 'Cristales arcanos', group: 'environment', defaultLayer: 'environment', gridW: 1.2, gridH: 1.2, lightFeet: 15, lightColor: '#38bdf8', primaryColor: '#0284c7', accentColor: '#7dd3fc', kind: 'crystal' },
  { id: 'env_stalagmite', name: 'Estalagmita', group: 'environment', defaultLayer: 'environment', gridW: 1, gridH: 1, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#475569', accentColor: '#334155', kind: 'stalagmite' },
  { id: 'env_mushrooms', name: 'Hongos gigantes', group: 'environment', defaultLayer: 'environment', gridW: 1.4, gridH: 1.4, lightFeet: 10, lightColor: '#a855f7', primaryColor: '#7e22ce', accentColor: '#e9d5ff', kind: 'mushrooms' },
  { id: 'env_campfire', name: 'Hoguera', group: 'environment', defaultLayer: 'environment', gridW: 1.2, gridH: 1.2, lightFeet: 25, lightColor: '#f97316', primaryColor: '#f97316', accentColor: '#78350f', kind: 'campfire' },
  { id: 'env_pond', name: 'Charca', group: 'environment', defaultLayer: 'floor', gridW: 2.4, gridH: 2.4, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#0284c7', accentColor: '#16a34a', kind: 'pond' },
  { id: 'env_lilies', name: 'Nenúfares', group: 'environment', defaultLayer: 'floor', gridW: 1.5, gridH: 1.5, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#16a34a', accentColor: '#f472b6', kind: 'pond' },

  // Objetos (25)
  { id: 'obj_torch', name: 'Antorcha de pie', group: 'objects', defaultLayer: 'furniture', gridW: 0.8, gridH: 0.8, lightFeet: 20, lightColor: '#f59e0b', primaryColor: '#f59e0b', accentColor: '#78350f', kind: 'torch' },
  { id: 'obj_brazier', name: 'Brasero encendido', group: 'objects', defaultLayer: 'furniture', gridW: 1, gridH: 1, lightFeet: 25, lightColor: '#f97316', primaryColor: '#ea580c', accentColor: '#475569', kind: 'brazier' },
  { id: 'obj_candelabra', name: 'Candelabro', group: 'objects', defaultLayer: 'furniture', gridW: 0.9, gridH: 0.9, lightFeet: 15, lightColor: '#fde047', primaryColor: '#facc15', accentColor: '#fef9c3', kind: 'candelabra' },
  { id: 'obj_chest', name: 'Cofre del tesoro', group: 'objects', defaultLayer: 'furniture', gridW: 1, gridH: 1, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#92400e', accentColor: '#facc15', kind: 'chest' },
  { id: 'obj_barrel', name: 'Barril', group: 'objects', defaultLayer: 'furniture', gridW: 0.9, gridH: 0.9, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#9a3412', accentColor: '#475569', kind: 'barrel' },
  { id: 'obj_barrels', name: 'Grupo de barriles', group: 'objects', defaultLayer: 'furniture', gridW: 1.4, gridH: 1.4, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#78350f', accentColor: '#64748b', kind: 'barrel' },
  { id: 'obj_crate', name: 'Caja de madera', group: 'objects', defaultLayer: 'furniture', gridW: 1, gridH: 1, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#b45309', accentColor: '#78350f', kind: 'crate' },
  { id: 'obj_table_long', name: 'Mesa larga', group: 'objects', defaultLayer: 'furniture', gridW: 2.2, gridH: 1.2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#854d0e', accentColor: '#713f12', kind: 'table' },
  { id: 'obj_table_round', name: 'Mesa redonda', group: 'objects', defaultLayer: 'furniture', gridW: 1.5, gridH: 1.5, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#92400e', accentColor: '#78350f', kind: 'round_table' },
  { id: 'obj_chair', name: 'Silla de madera', group: 'objects', defaultLayer: 'furniture', gridW: 0.8, gridH: 0.8, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#9a3412', accentColor: '#78350f', kind: 'chair' },
  { id: 'obj_bench', name: 'Banco', group: 'objects', defaultLayer: 'furniture', gridW: 1.6, gridH: 0.8, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#78350f', accentColor: '#57534e', kind: 'table' },
  { id: 'obj_bookshelf', name: 'Estantería de libros', group: 'objects', defaultLayer: 'furniture', gridW: 1.6, gridH: 0.9, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#78350f', accentColor: '#dc2626', kind: 'bookshelf' },
  { id: 'obj_bed', name: 'Cama', group: 'objects', defaultLayer: 'furniture', gridW: 1.4, gridH: 2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#991b1b', accentColor: '#78350f', kind: 'bed' },
  { id: 'obj_altar', name: 'Altar de piedra', group: 'objects', defaultLayer: 'furniture', gridW: 1.8, gridH: 1.2, lightFeet: 10, lightColor: '#f59e0b', primaryColor: '#64748b', accentColor: '#dc2626', kind: 'altar' },
  { id: 'obj_throne', name: 'Trono', group: 'objects', defaultLayer: 'furniture', gridW: 1.2, gridH: 1.2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#b91c1c', accentColor: '#facc15', kind: 'throne' },
  { id: 'obj_statue', name: 'Estatua', group: 'objects', defaultLayer: 'furniture', gridW: 1.3, gridH: 1.3, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#94a3b8', accentColor: '#475569', kind: 'statue' },
  { id: 'obj_cart', name: 'Carreta', group: 'objects', defaultLayer: 'furniture', gridW: 2.2, gridH: 1.4, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#92400e', accentColor: '#475569', kind: 'cart' },
  { id: 'obj_well', name: 'Pozo de piedra', group: 'objects', defaultLayer: 'furniture', gridW: 1.5, gridH: 1.5, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#64748b', accentColor: '#78350f', kind: 'well' },
  { id: 'obj_portal', name: 'Portal mágico', group: 'objects', defaultLayer: 'furniture', gridW: 1.8, gridH: 1.8, lightFeet: 20, lightColor: '#a855f7', primaryColor: '#7e22ce', accentColor: '#38bdf8', kind: 'portal' },
  { id: 'obj_cage', name: 'Jaula de hierro', group: 'objects', defaultLayer: 'furniture', gridW: 1.2, gridH: 1.2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#334155', accentColor: '#1e293b', kind: 'cage' },
  { id: 'obj_anvil', name: 'Yunque de herrero', group: 'objects', defaultLayer: 'furniture', gridW: 1, gridH: 1, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#334155', accentColor: '#64748b', kind: 'anvil' },
  { id: 'obj_cauldron', name: 'Caldero burbujeante', group: 'objects', defaultLayer: 'furniture', gridW: 1, gridH: 1, lightFeet: 10, lightColor: '#22c55e', primaryColor: '#1e293b', accentColor: '#22c55e', kind: 'cauldron' },
  { id: 'obj_weapons', name: 'Soporte de armas', group: 'objects', defaultLayer: 'furniture', gridW: 1.3, gridH: 0.8, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#78350f', accentColor: '#cbd5e1', kind: 'weapon_rack' },
  { id: 'obj_sarcophagus', name: 'Sarcófago', group: 'objects', defaultLayer: 'furniture', gridW: 1.2, gridH: 2.2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#64748b', accentColor: '#facc15', kind: 'sarcophagus' },
  { id: 'obj_tent', name: 'Tienda de campaña', group: 'objects', defaultLayer: 'environment', gridW: 2.2, gridH: 2.2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#b45309', accentColor: '#fef3c7', kind: 'tent' },

  // Construcciones (22)
  { id: 'str_wall_stone', name: 'Muro de piedra', group: 'structures', defaultLayer: 'environment', gridW: 2, gridH: 0.6, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#64748b', accentColor: '#475569', kind: 'wall' },
  { id: 'str_wall_brick', name: 'Muro de ladrillo', group: 'structures', defaultLayer: 'environment', gridW: 2, gridH: 0.6, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#991b1b', accentColor: '#7f1d1d', kind: 'wall' },
  { id: 'str_wall_wood', name: 'Muro de madera', group: 'structures', defaultLayer: 'environment', gridW: 2, gridH: 0.6, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#78350f', accentColor: '#92400e', kind: 'wall' },
  { id: 'str_wall_ruin', name: 'Muro en ruinas', group: 'structures', defaultLayer: 'environment', gridW: 2, gridH: 0.6, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#57534e', accentColor: '#4d7c0f', kind: 'wall' },
  { id: 'str_wall_door', name: 'Muro con puerta', group: 'structures', defaultLayer: 'environment', gridW: 2, gridH: 0.6, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#64748b', accentColor: '#78350f', kind: 'wall_door' },
  { id: 'str_wall_window', name: 'Muro con ventana', group: 'structures', defaultLayer: 'environment', gridW: 2, gridH: 0.6, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#64748b', accentColor: '#38bdf8', kind: 'wall_window' },
  { id: 'str_wall_corner', name: 'Esquina de muro', group: 'structures', defaultLayer: 'environment', gridW: 1.5, gridH: 1.5, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#64748b', accentColor: '#475569', kind: 'wall_corner' },
  { id: 'str_pillar', name: 'Columna dórica', group: 'structures', defaultLayer: 'environment', gridW: 1, gridH: 1, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#cbd5e1', accentColor: '#94a3b8', kind: 'pillar' },
  { id: 'str_pillar_broken', name: 'Columna rota', group: 'structures', defaultLayer: 'environment', gridW: 1, gridH: 1, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#94a3b8', accentColor: '#64748b', kind: 'pillar' },
  { id: 'str_arch', name: 'Arco de piedra', group: 'structures', defaultLayer: 'environment', gridW: 2, gridH: 0.8, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#64748b', accentColor: '#475569', kind: 'arch' },
  { id: 'str_stairs_stone', name: 'Escalera de piedra', group: 'structures', defaultLayer: 'floor', gridW: 1.6, gridH: 2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#64748b', accentColor: '#475569', kind: 'stairs' },
  { id: 'str_stairs_wood', name: 'Escalera de madera', group: 'structures', defaultLayer: 'floor', gridW: 1.4, gridH: 2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#92400e', accentColor: '#78350f', kind: 'stairs' },
  { id: 'str_bridge_wood', name: 'Puente de madera', group: 'structures', defaultLayer: 'floor', gridW: 3, gridH: 1.6, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#92400e', accentColor: '#78350f', kind: 'bridge' },
  { id: 'str_bridge_stone', name: 'Puente de piedra', group: 'structures', defaultLayer: 'floor', gridW: 3, gridH: 1.6, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#64748b', accentColor: '#475569', kind: 'bridge' },
  { id: 'str_gate_fort', name: 'Puerta fortificada', group: 'structures', defaultLayer: 'environment', gridW: 2.4, gridH: 0.9, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#475569', accentColor: '#78350f', kind: 'gate' },
  { id: 'str_dungeon_grate', name: 'Reja de mazmorra', group: 'structures', defaultLayer: 'environment', gridW: 2, gridH: 0.5, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#334155', accentColor: '#1e293b', kind: 'gate' },
  { id: 'str_palisade', name: 'Empalizada', group: 'structures', defaultLayer: 'environment', gridW: 2.2, gridH: 0.7, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#78350f', accentColor: '#92400e', kind: 'wall' },
  { id: 'str_fence', name: 'Valla de madera', group: 'structures', defaultLayer: 'furniture', gridW: 2, gridH: 0.5, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#a16207', accentColor: '#78350f', kind: 'wall' },
  { id: 'str_tower', name: 'Torreón modular', group: 'structures', defaultLayer: 'environment', gridW: 2.4, gridH: 2.4, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#64748b', accentColor: '#334155', kind: 'tower' },
  { id: 'str_platform', name: 'Plataforma elevada', group: 'structures', defaultLayer: 'floor', gridW: 2, gridH: 2, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#78350f', accentColor: '#475569', kind: 'platform' },
  { id: 'str_roof_wood', name: 'Tejado a dos aguas', group: 'structures', defaultLayer: 'roofs', gridW: 2.6, gridH: 2.6, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#7f1d1d', accentColor: '#78350f', kind: 'roof' },
  { id: 'str_roof_tiles', name: 'Tejado de tejas', group: 'structures', defaultLayer: 'roofs', gridW: 2.6, gridH: 2.6, lightFeet: 0, lightColor: '#f59e0b', primaryColor: '#334155', accentColor: '#1e293b', kind: 'roof' },
];

function smat(color: string | number, opts: { emissive?: string; opacity?: number; metal?: number } = {}) {
  return new THREE.MeshStandardMaterial({
    color,
    roughness: 0.75,
    metalness: opts.metal ?? 0.1,
    emissive: opts.emissive ? new THREE.Color(opts.emissive) : new THREE.Color(0x000000),
    emissiveIntensity: opts.emissive ? 0.65 : 0,
    transparent: opts.opacity !== undefined && opts.opacity < 1,
    opacity: opts.opacity ?? 1,
    flatShading: true,
  });
}

export function buildSceneryMesh(modelId: string): THREE.Group {
  const spec = SCENERY_CATALOG.find((s) => s.id === modelId) ?? SCENERY_CATALOG[0];
  const g = new THREE.Group();
  const m1 = smat(spec.primaryColor);
  const m2 = smat(spec.accentColor);

  switch (spec.kind) {
    case 'flowers': {
      for (const [fx, fz] of [[-0.25, 0.1], [0.22, -0.12], [0, 0.25], [-0.1, -0.22]]) {
        const stem = new THREE.Mesh(new THREE.CylinderGeometry(0.03, 0.03, 0.35, 5), m2);
        stem.position.set(fx, 0.18, fz);
        const bud = new THREE.Mesh(new THREE.DodecahedronGeometry(0.11), m1);
        bud.position.set(fx, 0.38, fz);
        g.add(stem, bud);
      }
      break;
    }
    case 'grass': {
      for (let i = 0; i < 6; i++) {
        const blade = new THREE.Mesh(new THREE.ConeGeometry(0.07, 0.55, 4), i % 2 === 0 ? m1 : m2);
        blade.position.set(((i % 3) - 1) * 0.18, 0.26, (Math.floor(i / 3) - 0.5) * 0.22);
        blade.rotation.z = ((i % 3) - 1) * 0.22;
        g.add(blade);
      }
      break;
    }
    case 'rock_pile': {
      const r1 = new THREE.Mesh(new THREE.DodecahedronGeometry(0.45), m1);
      r1.position.set(0, 0.35, 0);
      const r2 = new THREE.Mesh(new THREE.DodecahedronGeometry(0.32), m2);
      r2.position.set(0.32, 0.22, 0.18);
      const r3 = new THREE.Mesh(new THREE.DodecahedronGeometry(0.28), m1);
      r3.position.set(-0.28, 0.2, -0.15);
      g.add(r1, r2, r3);
      break;
    }
    case 'tree_round':
    case 'tree_birch':
    case 'tree_twisted':
    case 'tree_willow':
    case 'tree_swamp': {
      const trunk = new THREE.Mesh(new THREE.CylinderGeometry(0.14, 0.22, 1.05, 7), m2);
      trunk.position.y = 0.52;
      if (spec.kind === 'tree_twisted') trunk.rotation.z = 0.14;
      const c1 = new THREE.Mesh(new THREE.DodecahedronGeometry(0.55), m1);
      c1.position.y = 1.25;
      const c2 = new THREE.Mesh(new THREE.DodecahedronGeometry(0.42), m1);
      c2.position.set(0.26, 1.08, 0.12);
      g.add(trunk, c1, c2);
      break;
    }
    case 'tree_pine': {
      const trunk = new THREE.Mesh(new THREE.CylinderGeometry(0.11, 0.16, 0.65, 6), m2);
      trunk.position.y = 0.32;
      const l1 = new THREE.Mesh(new THREE.ConeGeometry(0.62, 0.72, 7), m1);
      l1.position.y = 0.78;
      const l2 = new THREE.Mesh(new THREE.ConeGeometry(0.48, 0.65, 7), m1);
      l2.position.y = 1.18;
      const l3 = new THREE.Mesh(new THREE.ConeGeometry(0.32, 0.55, 7), m1);
      l3.position.y = 1.54;
      g.add(trunk, l1, l2, l3);
      break;
    }
    case 'tree_dead': {
      const trunk = new THREE.Mesh(new THREE.CylinderGeometry(0.09, 0.18, 1.2, 6), m1);
      trunk.position.y = 0.6;
      const b1 = new THREE.Mesh(new THREE.CylinderGeometry(0.04, 0.07, 0.6, 5), m1);
      b1.position.set(-0.22, 0.96, 0);
      b1.rotation.z = 0.7;
      const b2 = new THREE.Mesh(new THREE.CylinderGeometry(0.04, 0.07, 0.55, 5), m1);
      b2.position.set(0.2, 1.05, 0.05);
      b2.rotation.z = -0.65;
      g.add(trunk, b1, b2);
      break;
    }
    case 'bush': {
      const b1 = new THREE.Mesh(new THREE.DodecahedronGeometry(0.38), m1);
      b1.position.y = 0.3;
      const b2 = new THREE.Mesh(new THREE.DodecahedronGeometry(0.28), m2);
      b2.position.set(0.22, 0.22, 0.12);
      g.add(b1, b2);
      break;
    }
    case 'fern': {
      for (let i = 0; i < 5; i++) {
        const ang = (i / 5) * Math.PI * 2;
        const leaf = new THREE.Mesh(new THREE.BoxGeometry(0.16, 0.04, 0.65), m1);
        leaf.position.set(Math.cos(ang) * 0.25, 0.22, Math.sin(ang) * 0.25);
        leaf.rotation.y = -ang;
        leaf.rotation.x = -0.35;
        g.add(leaf);
      }
      break;
    }
    case 'log': {
      const log = new THREE.Mesh(new THREE.CylinderGeometry(0.2, 0.22, 1.4, 8), m1);
      log.rotation.z = Math.PI / 2;
      log.position.y = 0.22;
      g.add(log);
      break;
    }
    case 'stump': {
      const stump = new THREE.Mesh(new THREE.CylinderGeometry(0.28, 0.34, 0.45, 8), m1);
      stump.position.y = 0.22;
      g.add(stump);
      break;
    }
    case 'crystal': {
      const em = smat(spec.primaryColor, { emissive: spec.lightColor });
      for (const [cx, cz, h, rot] of [[0, 0, 1.0, 0], [-0.22, 0.15, 0.68, 0.3], [0.22, -0.1, 0.72, -0.25]]) {
        const cr = new THREE.Mesh(new THREE.ConeGeometry(0.16, h, 5), em);
        cr.position.set(cx, h / 2, cz);
        cr.rotation.z = rot;
        g.add(cr);
      }
      break;
    }
    case 'stalagmite': {
      const st = new THREE.Mesh(new THREE.ConeGeometry(0.32, 1.25, 6), m1);
      st.position.y = 0.62;
      g.add(st);
      break;
    }
    case 'mushrooms': {
      const capM = smat(spec.primaryColor, { emissive: spec.lightColor });
      for (const [mx, mz, sc] of [[0, 0, 1], [0.28, 0.18, 0.65], [-0.26, -0.12, 0.55]]) {
        const stalk = new THREE.Mesh(new THREE.CylinderGeometry(0.08 * sc, 0.1 * sc, 0.5 * sc, 6), m2);
        stalk.position.set(mx, 0.25 * sc, mz);
        const cap = new THREE.Mesh(new THREE.ConeGeometry(0.32 * sc, 0.25 * sc, 8), capM);
        cap.position.set(mx, 0.55 * sc, mz);
        g.add(stalk, cap);
      }
      break;
    }
    case 'campfire': {
      const flameM = smat(spec.primaryColor, { emissive: spec.lightColor });
      for (let i = 0; i < 4; i++) {
        const ang = (i / 4) * Math.PI;
        const lg = new THREE.Mesh(new THREE.CylinderGeometry(0.06, 0.06, 0.7, 6), m2);
        lg.rotation.z = Math.PI / 2;
        lg.rotation.y = ang;
        lg.position.y = 0.08;
        g.add(lg);
      }
      const flame = new THREE.Mesh(new THREE.ConeGeometry(0.24, 0.65, 6), flameM);
      flame.position.y = 0.36;
      g.add(flame);
      break;
    }
    case 'pond': {
      const water = new THREE.Mesh(new THREE.CylinderGeometry(0.85, 0.85, 0.05, 16), smat(spec.primaryColor, { opacity: 0.8 }));
      water.position.y = 0.03;
      const pad = new THREE.Mesh(new THREE.CylinderGeometry(0.2, 0.2, 0.03, 10), m2);
      pad.position.set(0.25, 0.06, 0.15);
      g.add(water, pad);
      break;
    }
    case 'torch': {
      const pole = new THREE.Mesh(new THREE.CylinderGeometry(0.05, 0.07, 1.1, 6), m2);
      pole.position.y = 0.55;
      const fire = new THREE.Mesh(new THREE.ConeGeometry(0.14, 0.35, 6), smat(spec.primaryColor, { emissive: spec.lightColor }));
      fire.position.y = 1.22;
      g.add(pole, fire);
      break;
    }
    case 'brazier': {
      const bowl = new THREE.Mesh(new THREE.CylinderGeometry(0.4, 0.22, 0.45, 8), m2);
      bowl.position.y = 0.42;
      const fire = new THREE.Mesh(new THREE.ConeGeometry(0.28, 0.5, 6), smat(spec.primaryColor, { emissive: spec.lightColor }));
      fire.position.y = 0.78;
      g.add(bowl, fire);
      break;
    }
    case 'candelabra': {
      const base = new THREE.Mesh(new THREE.CylinderGeometry(0.06, 0.18, 0.8, 8), m1);
      base.position.y = 0.4;
      const top = new THREE.Mesh(new THREE.BoxGeometry(0.5, 0.06, 0.08), m1);
      top.position.y = 0.82;
      g.add(base, top);
      for (const cx of [-0.2, 0, 0.2]) {
        const fl = new THREE.Mesh(new THREE.SphereGeometry(0.06, 6, 6), smat('#fef08a', { emissive: spec.lightColor }));
        fl.position.set(cx, 0.96, 0);
        g.add(fl);
      }
      break;
    }
    case 'chest': {
      const box = new THREE.Mesh(new THREE.BoxGeometry(0.8, 0.48, 0.55), m1);
      box.position.y = 0.24;
      const trim = new THREE.Mesh(new THREE.BoxGeometry(0.84, 0.08, 0.58), m2);
      trim.position.y = 0.42;
      g.add(box, trim);
      break;
    }
    case 'barrel': {
      const b = new THREE.Mesh(new THREE.CylinderGeometry(0.28, 0.26, 0.68, 10), m1);
      b.position.y = 0.34;
      const hoop = new THREE.Mesh(new THREE.TorusGeometry(0.28, 0.025, 5, 12), m2);
      hoop.rotation.x = Math.PI / 2;
      hoop.position.y = 0.45;
      g.add(b, hoop);
      break;
    }
    case 'crate': {
      const c = new THREE.Mesh(new THREE.BoxGeometry(0.68, 0.68, 0.68), m1);
      c.position.y = 0.34;
      g.add(c);
      break;
    }
    case 'table': {
      const top = new THREE.Mesh(new THREE.BoxGeometry(1.5, 0.1, 0.85), m1);
      top.position.y = 0.56;
      const legGeo = new THREE.BoxGeometry(0.1, 0.55, 0.1);
      for (const [lx, lz] of [[-0.64, -0.32], [0.64, -0.32], [-0.64, 0.32], [0.64, 0.32]]) {
        const l = new THREE.Mesh(legGeo, m2);
        l.position.set(lx, 0.27, lz);
        g.add(l);
      }
      g.add(top);
      break;
    }
    case 'round_table': {
      const top = new THREE.Mesh(new THREE.CylinderGeometry(0.65, 0.65, 0.1, 12), m1);
      top.position.y = 0.56;
      const ped = new THREE.Mesh(new THREE.CylinderGeometry(0.14, 0.28, 0.55, 8), m2);
      ped.position.y = 0.27;
      g.add(top, ped);
      break;
    }
    case 'chair': {
      const seat = new THREE.Mesh(new THREE.BoxGeometry(0.42, 0.08, 0.42), m1);
      seat.position.y = 0.34;
      const back = new THREE.Mesh(new THREE.BoxGeometry(0.42, 0.46, 0.08), m2);
      back.position.set(0, 0.58, -0.17);
      g.add(seat, back);
      break;
    }
    case 'bookshelf': {
      const frame = new THREE.Mesh(new THREE.BoxGeometry(1.1, 1.3, 0.38), m1);
      frame.position.y = 0.65;
      const books = new THREE.Mesh(new THREE.BoxGeometry(0.96, 0.22, 0.4), m2);
      books.position.y = 0.85;
      g.add(frame, books);
      break;
    }
    case 'bed': {
      const frame = new THREE.Mesh(new THREE.BoxGeometry(0.95, 0.3, 1.45), m2);
      frame.position.y = 0.15;
      const blanket = new THREE.Mesh(new THREE.BoxGeometry(0.88, 0.18, 1.1), m1);
      blanket.position.set(0, 0.34, 0.12);
      const pillow = new THREE.Mesh(new THREE.BoxGeometry(0.65, 0.14, 0.28), smat('#f8fafc'));
      pillow.position.set(0, 0.35, -0.52);
      g.add(frame, blanket, pillow);
      break;
    }
    case 'altar': {
      const slab = new THREE.Mesh(new THREE.BoxGeometry(1.3, 0.65, 0.78), m1);
      slab.position.y = 0.32;
      const cloth = new THREE.Mesh(new THREE.BoxGeometry(0.7, 0.68, 0.82), m2);
      cloth.position.y = 0.32;
      g.add(slab, cloth);
      break;
    }
    case 'throne': {
      const seat = new THREE.Mesh(new THREE.BoxGeometry(0.68, 0.4, 0.68), m2);
      seat.position.y = 0.2;
      const back = new THREE.Mesh(new THREE.BoxGeometry(0.68, 1.1, 0.16), m1);
      back.position.set(0, 0.75, -0.26);
      g.add(seat, back);
      break;
    }
    case 'statue': {
      const ped = new THREE.Mesh(new THREE.BoxGeometry(0.75, 0.45, 0.75), m2);
      ped.position.y = 0.22;
      const fig = new THREE.Mesh(new THREE.CylinderGeometry(0.22, 0.3, 0.95, 8), m1);
      fig.position.y = 0.9;
      const hd = new THREE.Mesh(new THREE.SphereGeometry(0.18, 8, 8), m1);
      hd.position.y = 1.5;
      g.add(ped, fig, hd);
      break;
    }
    case 'cart': {
      const bed = new THREE.Mesh(new THREE.BoxGeometry(1.3, 0.35, 0.85), m1);
      bed.position.y = 0.45;
      const wGeo = new THREE.CylinderGeometry(0.28, 0.28, 0.08, 10);
      for (const [wx, wz] of [[-0.45, 0.48], [0.45, 0.48], [-0.45, -0.48], [0.45, -0.48]]) {
        const w = new THREE.Mesh(wGeo, m2);
        w.rotation.x = Math.PI / 2;
        w.position.set(wx, 0.28, wz);
        g.add(w);
      }
      g.add(bed);
      break;
    }
    case 'well': {
      const ring = new THREE.Mesh(new THREE.CylinderGeometry(0.55, 0.6, 0.55, 12, 1, true), m1);
      ring.position.y = 0.27;
      const roof = new THREE.Mesh(new THREE.ConeGeometry(0.68, 0.45, 4), m2);
      roof.position.y = 1.15;
      roof.rotation.y = Math.PI / 4;
      g.add(ring, roof);
      break;
    }
    case 'portal': {
      const ring = new THREE.Mesh(new THREE.TorusGeometry(0.65, 0.12, 8, 16), m1);
      ring.position.y = 0.78;
      const vortex = new THREE.Mesh(new THREE.CircleGeometry(0.56, 16), smat(spec.accentColor, { emissive: spec.lightColor, opacity: 0.78 }));
      vortex.position.y = 0.78;
      g.add(ring, vortex);
      break;
    }
    case 'cage': {
      const top = new THREE.Mesh(new THREE.CylinderGeometry(0.45, 0.45, 0.06, 8), m1);
      top.position.y = 0.95;
      const bot = new THREE.Mesh(new THREE.CylinderGeometry(0.45, 0.45, 0.06, 8), m1);
      bot.position.y = 0.03;
      g.add(top, bot);
      for (let i = 0; i < 6; i++) {
        const a = (i / 6) * Math.PI * 2;
        const bar = new THREE.Mesh(new THREE.CylinderGeometry(0.03, 0.03, 0.92, 5), m2);
        bar.position.set(Math.cos(a) * 0.4, 0.49, Math.sin(a) * 0.4);
        g.add(bar);
      }
      break;
    }
    case 'anvil': {
      const base = new THREE.Mesh(new THREE.BoxGeometry(0.45, 0.35, 0.35), m2);
      base.position.y = 0.18;
      const top = new THREE.Mesh(new THREE.BoxGeometry(0.75, 0.22, 0.32), m1);
      top.position.y = 0.46;
      g.add(base, top);
      break;
    }
    case 'cauldron': {
      const pot = new THREE.Mesh(new THREE.SphereGeometry(0.42, 10, 8), m1);
      pot.position.y = 0.35;
      const brew = new THREE.Mesh(new THREE.CylinderGeometry(0.32, 0.32, 0.06, 10), smat(spec.accentColor, { emissive: spec.lightColor }));
      brew.position.y = 0.65;
      g.add(pot, brew);
      break;
    }
    case 'weapon_rack': {
      const frame = new THREE.Mesh(new THREE.BoxGeometry(0.95, 0.85, 0.2), m1);
      frame.position.y = 0.42;
      const spear = new THREE.Mesh(new THREE.CylinderGeometry(0.03, 0.03, 1.15, 6), m2);
      spear.position.set(-0.2, 0.6, 0.14);
      g.add(frame, spear);
      break;
    }
    case 'sarcophagus': {
      const tomb = new THREE.Mesh(new THREE.BoxGeometry(0.85, 0.48, 1.65), m1);
      tomb.position.y = 0.24;
      const lid = new THREE.Mesh(new THREE.BoxGeometry(0.72, 0.14, 1.5), m2);
      lid.position.y = 0.55;
      g.add(tomb, lid);
      break;
    }
    case 'tent': {
      const tent = new THREE.Mesh(new THREE.ConeGeometry(0.95, 1.15, 4), m1);
      tent.rotation.y = Math.PI / 4;
      tent.position.y = 0.58;
      g.add(tent);
      break;
    }
    case 'wall': {
      const w = new THREE.Mesh(new THREE.BoxGeometry(1.6, 1.05, 0.34), m1);
      w.position.y = 0.52;
      g.add(w);
      break;
    }
    case 'wall_door': {
      const lw = new THREE.Mesh(new THREE.BoxGeometry(0.48, 1.1, 0.34), m1);
      lw.position.set(-0.56, 0.55, 0);
      const rw = new THREE.Mesh(new THREE.BoxGeometry(0.48, 1.1, 0.34), m1);
      rw.position.set(0.56, 0.55, 0);
      const lintel = new THREE.Mesh(new THREE.BoxGeometry(1.6, 0.28, 0.36), m1);
      lintel.position.set(0, 0.96, 0);
      const door = new THREE.Mesh(new THREE.BoxGeometry(0.62, 0.82, 0.1), m2);
      door.position.set(0, 0.41, 0);
      g.add(lw, rw, lintel, door);
      break;
    }
    case 'wall_window': {
      const bot = new THREE.Mesh(new THREE.BoxGeometry(1.6, 0.42, 0.34), m1);
      bot.position.y = 0.21;
      const glass = new THREE.Mesh(new THREE.BoxGeometry(0.65, 0.48, 0.08), smat(spec.accentColor, { opacity: 0.6 }));
      glass.position.y = 0.66;
      const top = new THREE.Mesh(new THREE.BoxGeometry(1.6, 0.22, 0.34), m1);
      top.position.y = 1.0;
      g.add(bot, glass, top);
      break;
    }
    case 'wall_corner': {
      const a = new THREE.Mesh(new THREE.BoxGeometry(1.2, 1.05, 0.32), m1);
      a.position.set(0.15, 0.52, -0.4);
      const b = new THREE.Mesh(new THREE.BoxGeometry(0.32, 1.05, 1.2), m1);
      b.position.set(-0.4, 0.52, 0.15);
      g.add(a, b);
      break;
    }
    case 'pillar': {
      const col = new THREE.Mesh(new THREE.CylinderGeometry(0.24, 0.28, spec.id.includes('broken') ? 0.68 : 1.35, 10), m1);
      col.position.y = spec.id.includes('broken') ? 0.34 : 0.68;
      const base = new THREE.Mesh(new THREE.BoxGeometry(0.68, 0.16, 0.68), m2);
      base.position.y = 0.08;
      g.add(col, base);
      break;
    }
    case 'arch': {
      const l = new THREE.Mesh(new THREE.BoxGeometry(0.32, 1.1, 0.4), m1);
      l.position.set(-0.55, 0.55, 0);
      const r = new THREE.Mesh(new THREE.BoxGeometry(0.32, 1.1, 0.4), m1);
      r.position.set(0.55, 0.55, 0);
      const top = new THREE.Mesh(new THREE.BoxGeometry(1.45, 0.32, 0.42), m2);
      top.position.y = 1.18;
      g.add(l, r, top);
      break;
    }
    case 'stairs': {
      for (let i = 0; i < 5; i++) {
        const step = new THREE.Mesh(new THREE.BoxGeometry(0.95, 0.18, 0.26), i % 2 === 0 ? m1 : m2);
        step.position.set(0, 0.09 + i * 0.16, -0.5 + i * 0.24);
        g.add(step);
      }
      break;
    }
    case 'bridge': {
      const deck = new THREE.Mesh(new THREE.BoxGeometry(1.8, 0.14, 0.95), m1);
      deck.position.y = 0.28;
      const r1 = new THREE.Mesh(new THREE.BoxGeometry(1.8, 0.28, 0.08), m2);
      r1.position.set(0, 0.46, 0.44);
      const r2 = new THREE.Mesh(new THREE.BoxGeometry(1.8, 0.28, 0.08), m2);
      r2.position.set(0, 0.46, -0.44);
      g.add(deck, r1, r2);
      break;
    }
    case 'gate': {
      const f = new THREE.Mesh(new THREE.BoxGeometry(1.6, 1.2, 0.32), m1);
      f.position.y = 0.6;
      const d = new THREE.Mesh(new THREE.BoxGeometry(1.0, 0.95, 0.14), m2);
      d.position.y = 0.48;
      g.add(f, d);
      break;
    }
    case 'tower': {
      const body = new THREE.Mesh(new THREE.CylinderGeometry(0.62, 0.68, 1.5, 10), m1);
      body.position.y = 0.75;
      const crown = new THREE.Mesh(new THREE.CylinderGeometry(0.72, 0.68, 0.24, 10), m2);
      crown.position.y = 1.58;
      g.add(body, crown);
      break;
    }
    case 'platform': {
      const plat = new THREE.Mesh(new THREE.BoxGeometry(1.4, 0.35, 1.4), m1);
      plat.position.y = 0.18;
      g.add(plat);
      break;
    }
    case 'roof': {
      const roof = new THREE.Mesh(new THREE.ConeGeometry(1.1, 0.85, 4), m1);
      roof.rotation.y = Math.PI / 4;
      roof.position.y = 0.48;
      g.add(roof);
      break;
    }
  }

  return g;
}
