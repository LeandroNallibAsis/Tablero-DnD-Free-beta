import * as THREE from 'three';

export type MiniatureGroup = 'characters' | 'creatures' | 'rivals';

export interface MiniatureSpec {
  id: string;
  name: string;
  group: MiniatureGroup;
  defaultSize: number;
  defaultHp: number;
  defaultAc: number;
  primaryColor: string;
  accentColor: string;
  kind:
    | 'knight'
    | 'soldier'
    | 'druid'
    | 'nomad'
    | 'peasant'
    | 'witch'
    | 'bard'
    | 'king'
    | 'queen'
    | 'rogue'
    | 'sorcerer'
    | 'wizard'
    | 'paladin'
    | 'barbarian'
    | 'dragon'
    | 'golem'
    | 'bee'
    | 'cobra'
    | 'bat'
    | 'mimic'
    | 'wolf'
    | 'spider'
    | 'owlbear'
    | 'fire_elem'
    | 'earth_elem'
    | 'skeleton'
    | 'zombie'
    | 'ghost'
    | 'ooze'
    | 'griffin'
    | 'hydra'
    | 'treant'
    | 'goblin'
    | 'goblin_archer'
    | 'orc'
    | 'orc_chief'
    | 'ogre'
    | 'troll'
    | 'kobold'
    | 'bandit'
    | 'bandit_captain'
    | 'cultist'
    | 'fanatic'
    | 'guard'
    | 'assassin'
    | 'necromancer'
    | 'lich'
    | 'death_knight';
}

export const MINIATURES_CATALOG: MiniatureSpec[] = [
  // Personajes (14)
  { id: 'char_knight', name: 'Caballero', group: 'characters', defaultSize: 1, defaultHp: 32, defaultAc: 18, primaryColor: '#64748b', accentColor: '#cbd5e1', kind: 'knight' },
  { id: 'char_soldier', name: 'Soldado', group: 'characters', defaultSize: 1, defaultHp: 24, defaultAc: 16, primaryColor: '#475569', accentColor: '#e2e8f0', kind: 'soldier' },
  { id: 'char_druid', name: 'Druida', group: 'characters', defaultSize: 1, defaultHp: 22, defaultAc: 14, primaryColor: '#15803d', accentColor: '#86efac', kind: 'druid' },
  { id: 'char_nomad', name: 'Nómada', group: 'characters', defaultSize: 1, defaultHp: 24, defaultAc: 15, primaryColor: '#1d4ed8', accentColor: '#f59e0b', kind: 'nomad' },
  { id: 'char_peasant', name: 'Campesino', group: 'characters', defaultSize: 1, defaultHp: 10, defaultAc: 10, primaryColor: '#78350f', accentColor: '#38bdf8', kind: 'peasant' },
  { id: 'char_witch', name: 'Bruja', group: 'characters', defaultSize: 1, defaultHp: 18, defaultAc: 12, primaryColor: '#7f1d1d', accentColor: '#c084fc', kind: 'witch' },
  { id: 'char_bard', name: 'Bardo', group: 'characters', defaultSize: 1, defaultHp: 20, defaultAc: 14, primaryColor: '#9333ea', accentColor: '#fbbf24', kind: 'bard' },
  { id: 'char_king', name: 'Rey', group: 'characters', defaultSize: 1, defaultHp: 28, defaultAc: 15, primaryColor: '#b91c1c', accentColor: '#facc15', kind: 'king' },
  { id: 'char_queen', name: 'Reina', group: 'characters', defaultSize: 1, defaultHp: 24, defaultAc: 14, primaryColor: '#be185d', accentColor: '#fde047', kind: 'queen' },
  { id: 'char_rogue', name: 'Pícaro', group: 'characters', defaultSize: 1, defaultHp: 21, defaultAc: 15, primaryColor: '#7c2d12', accentColor: '#1e293b', kind: 'rogue' },
  { id: 'char_sorcerer', name: 'Hechicero', group: 'characters', defaultSize: 1, defaultHp: 19, defaultAc: 13, primaryColor: '#991b1b', accentColor: '#38bdf8', kind: 'sorcerer' },
  { id: 'char_wizard', name: 'Mago', group: 'characters', defaultSize: 1, defaultHp: 18, defaultAc: 12, primaryColor: '#1e40af', accentColor: '#fbbf24', kind: 'wizard' },
  { id: 'char_paladin', name: 'Paladín', group: 'characters', defaultSize: 1, defaultHp: 34, defaultAc: 18, primaryColor: '#eab308', accentColor: '#f8fafc', kind: 'paladin' },
  { id: 'char_barbarian', name: 'Bárbaro', group: 'characters', defaultSize: 1, defaultHp: 38, defaultAc: 14, primaryColor: '#9a3412', accentColor: '#cbd5e1', kind: 'barbarian' },

  // Criaturas (18)
  { id: 'cre_dragon', name: 'Dragón', group: 'creatures', defaultSize: 3, defaultHp: 178, defaultAc: 18, primaryColor: '#b91c1c', accentColor: '#fbbf24', kind: 'dragon' },
  { id: 'cre_golem', name: 'Gólem', group: 'creatures', defaultSize: 2, defaultHp: 114, defaultAc: 17, primaryColor: '#334155', accentColor: '#ef4444', kind: 'golem' },
  { id: 'cre_bee', name: 'Abeja gigante', group: 'creatures', defaultSize: 1, defaultHp: 18, defaultAc: 12, primaryColor: '#eab308', accentColor: '#0f172a', kind: 'bee' },
  { id: 'cre_cobra', name: 'Cobra real', group: 'creatures', defaultSize: 2, defaultHp: 45, defaultAc: 14, primaryColor: '#6d28d9', accentColor: '#84cc16', kind: 'cobra' },
  { id: 'cre_bat', name: 'Murciélago de un ojo', group: 'creatures', defaultSize: 1, defaultHp: 16, defaultAc: 13, primaryColor: '#1e1b4b', accentColor: '#f59e0b', kind: 'bat' },
  { id: 'cre_mimic', name: 'Mímico', group: 'creatures', defaultSize: 1, defaultHp: 58, defaultAc: 12, primaryColor: '#b45309', accentColor: '#ef4444', kind: 'mimic' },
  { id: 'cre_wolf', name: 'Lobo huargo', group: 'creatures', defaultSize: 2, defaultHp: 37, defaultAc: 14, primaryColor: '#475569', accentColor: '#cbd5e1', kind: 'wolf' },
  { id: 'cre_spider', name: 'Araña gigante', group: 'creatures', defaultSize: 2, defaultHp: 26, defaultAc: 14, primaryColor: '#1e293b', accentColor: '#22c55e', kind: 'spider' },
  { id: 'cre_owlbear', name: 'Oso lechuza', group: 'creatures', defaultSize: 2, defaultHp: 59, defaultAc: 13, primaryColor: '#78350f', accentColor: '#fef3c7', kind: 'owlbear' },
  { id: 'cre_fire_elem', name: 'Elemental de fuego', group: 'creatures', defaultSize: 2, defaultHp: 102, defaultAc: 13, primaryColor: '#ea580c', accentColor: '#fef08a', kind: 'fire_elem' },
  { id: 'cre_earth_elem', name: 'Elemental de tierra', group: 'creatures', defaultSize: 2, defaultHp: 126, defaultAc: 17, primaryColor: '#57534e', accentColor: '#a8a29e', kind: 'earth_elem' },
  { id: 'cre_skeleton', name: 'Esqueleto', group: 'creatures', defaultSize: 1, defaultHp: 13, defaultAc: 13, primaryColor: '#e2e8f0', accentColor: '#475569', kind: 'skeleton' },
  { id: 'cre_zombie', name: 'Zombi', group: 'creatures', defaultSize: 1, defaultHp: 22, defaultAc: 8, primaryColor: '#4d7c0f', accentColor: '#7f1d1d', kind: 'zombie' },
  { id: 'cre_ghost', name: 'Fantasma', group: 'creatures', defaultSize: 1, defaultHp: 45, defaultAc: 11, primaryColor: '#38bdf8', accentColor: '#e0f2fe', kind: 'ghost' },
  { id: 'cre_ooze', name: 'Limo gelatinoso', group: 'creatures', defaultSize: 2, defaultHp: 84, defaultAc: 6, primaryColor: '#16a34a', accentColor: '#bbf7d0', kind: 'ooze' },
  { id: 'cre_griffin', name: 'Grifo', group: 'creatures', defaultSize: 2, defaultHp: 59, defaultAc: 12, primaryColor: '#d97706', accentColor: '#fef3c7', kind: 'griffin' },
  { id: 'cre_hydra', name: 'Hidra', group: 'creatures', defaultSize: 3, defaultHp: 172, defaultAc: 15, primaryColor: '#0f766e', accentColor: '#2dd4bf', kind: 'hydra' },
  { id: 'cre_treant', name: 'Ent / Treant', group: 'creatures', defaultSize: 3, defaultHp: 138, defaultAc: 16, primaryColor: '#713f12', accentColor: '#166534', kind: 'treant' },

  // Rivales (16)
  { id: 'riv_goblin', name: 'Goblin', group: 'rivals', defaultSize: 1, defaultHp: 7, defaultAc: 15, primaryColor: '#15803d', accentColor: '#78350f', kind: 'goblin' },
  { id: 'riv_goblin_archer', name: 'Arquero goblin', group: 'rivals', defaultSize: 1, defaultHp: 7, defaultAc: 14, primaryColor: '#166534', accentColor: '#f59e0b', kind: 'goblin_archer' },
  { id: 'riv_orc', name: 'Orco guerrero', group: 'rivals', defaultSize: 1, defaultHp: 15, defaultAc: 13, primaryColor: '#3f6212', accentColor: '#991b1b', kind: 'orc' },
  { id: 'riv_orc_chief', name: 'Jefe orco', group: 'rivals', defaultSize: 1, defaultHp: 45, defaultAc: 16, primaryColor: '#365314', accentColor: '#dc2626', kind: 'orc_chief' },
  { id: 'riv_ogre', name: 'Ogro', group: 'rivals', defaultSize: 2, defaultHp: 59, defaultAc: 11, primaryColor: '#a16207', accentColor: '#78350f', kind: 'ogre' },
  { id: 'riv_troll', name: 'Troll', group: 'rivals', defaultSize: 2, defaultHp: 84, defaultAc: 15, primaryColor: '#047857', accentColor: '#65a30d', kind: 'troll' },
  { id: 'riv_kobold', name: 'Kobold', group: 'rivals', defaultSize: 1, defaultHp: 5, defaultAc: 12, primaryColor: '#b45309', accentColor: '#f87171', kind: 'kobold' },
  { id: 'riv_bandit', name: 'Bandido', group: 'rivals', defaultSize: 1, defaultHp: 11, defaultAc: 12, primaryColor: '#78350f', accentColor: '#dc2626', kind: 'bandit' },
  { id: 'riv_bandit_cap', name: 'Capitán bandido', group: 'rivals', defaultSize: 1, defaultHp: 65, defaultAc: 15, primaryColor: '#7f1d1d', accentColor: '#fbbf24', kind: 'bandit_captain' },
  { id: 'riv_cultist', name: 'Cultista', group: 'rivals', defaultSize: 1, defaultHp: 9, defaultAc: 12, primaryColor: '#581c87', accentColor: '#a855f7', kind: 'cultist' },
  { id: 'riv_fanatic', name: 'Fanático del culto', group: 'rivals', defaultSize: 1, defaultHp: 33, defaultAc: 13, primaryColor: '#4c1d95', accentColor: '#f43f5e', kind: 'fanatic' },
  { id: 'riv_guard', name: 'Guardia real', group: 'rivals', defaultSize: 1, defaultHp: 22, defaultAc: 16, primaryColor: '#475569', accentColor: '#dc2626', kind: 'guard' },
  { id: 'riv_assassin', name: 'Asesino', group: 'rivals', defaultSize: 1, defaultHp: 78, defaultAc: 15, primaryColor: '#0f172a', accentColor: '#ef4444', kind: 'assassin' },
  { id: 'riv_necromancer', name: 'Nigromante', group: 'rivals', defaultSize: 1, defaultHp: 44, defaultAc: 12, primaryColor: '#312e81', accentColor: '#22c55e', kind: 'necromancer' },
  { id: 'riv_lich', name: 'Lich', group: 'rivals', defaultSize: 1, defaultHp: 135, defaultAc: 17, primaryColor: '#1e1b4b', accentColor: '#38bdf8', kind: 'lich' },
  { id: 'riv_death_knight', name: 'Caballero oscuro', group: 'rivals', defaultSize: 1, defaultHp: 120, defaultAc: 20, primaryColor: '#111827', accentColor: '#ef4444', kind: 'death_knight' },
];

function mat(color: string | number, opts: { metal?: number; rough?: number; emissive?: string | number; opacity?: number } = {}) {
  return new THREE.MeshStandardMaterial({
    color,
    metalness: opts.metal ?? 0.18,
    roughness: opts.rough ?? 0.65,
    emissive: opts.emissive ? new THREE.Color(opts.emissive) : new THREE.Color(0x000000),
    emissiveIntensity: opts.emissive ? 0.45 : 0,
    transparent: opts.opacity !== undefined && opts.opacity < 1,
    opacity: opts.opacity ?? 1,
    flatShading: true,
  });
}

function addHumanoid(
  g: THREE.Group,
  primary: string,
  accent: string,
  opts: {
    scale?: number;
    hat?: 'none' | 'helm' | 'cap' | 'witch' | 'crown' | 'tiara' | 'hood' | 'horns' | 'flowers';
    robe?: boolean;
    weapon?: 'sword' | 'staff' | 'bow' | 'axe' | 'lute' | 'dagger' | 'none';
    shield?: boolean;
    cape?: boolean;
    skin?: string;
    emissive?: string;
  } = {}
) {
  const s = opts.scale ?? 1;
  const skinMat = mat(opts.skin ?? '#f1c27d', { rough: 0.75 });
  const bodyMat = mat(primary, { metal: opts.hat === 'helm' ? 0.5 : 0.15, emissive: opts.emissive });
  const accMat = mat(accent, { metal: 0.35, emissive: opts.emissive });

  // Piernas o túnica
  if (opts.robe) {
    const skirt = new THREE.Mesh(new THREE.CylinderGeometry(0.19 * s, 0.28 * s, 0.58 * s, 8), bodyMat);
    skirt.position.y = 0.29 * s;
    g.add(skirt);
  } else {
    const legGeo = new THREE.BoxGeometry(0.13 * s, 0.42 * s, 0.14 * s);
    const lLeg = new THREE.Mesh(legGeo, mat('#1e293b'));
    lLeg.position.set(-0.1 * s, 0.21 * s, 0);
    const rLeg = new THREE.Mesh(legGeo, mat('#1e293b'));
    rLeg.position.set(0.1 * s, 0.21 * s, 0);
    g.add(lLeg, rLeg);
  }

  // Torso
  const torso = new THREE.Mesh(new THREE.BoxGeometry(0.42 * s, 0.48 * s, 0.24 * s), bodyMat);
  torso.position.y = 0.65 * s;
  g.add(torso);

  // Pechera o cinturón
  const belt = new THREE.Mesh(new THREE.BoxGeometry(0.44 * s, 0.08 * s, 0.26 * s), accMat);
  belt.position.y = 0.45 * s;
  g.add(belt);

  // Brazos
  const armGeo = new THREE.BoxGeometry(0.12 * s, 0.38 * s, 0.12 * s);
  const lArm = new THREE.Mesh(armGeo, bodyMat);
  lArm.position.set(-0.29 * s, 0.63 * s, 0);
  lArm.rotation.z = 0.15;
  const rArm = new THREE.Mesh(armGeo, bodyMat);
  rArm.position.set(0.29 * s, 0.63 * s, 0.05 * s);
  rArm.rotation.z = -0.2;
  rArm.rotation.x = -0.35;
  g.add(lArm, rArm);

  // Cabeza
  const head = new THREE.Mesh(new THREE.SphereGeometry(0.16 * s, 10, 8), skinMat);
  head.position.y = 1.06 * s;
  g.add(head);

  // Capa
  if (opts.cape) {
    const cape = new THREE.Mesh(new THREE.BoxGeometry(0.38 * s, 0.58 * s, 0.04 * s), accMat);
    cape.position.set(0, 0.56 * s, -0.15 * s);
    cape.rotation.x = 0.14;
    g.add(cape);
  }

  // Sombrero / Casco
  if (opts.hat === 'helm') {
    const helm = new THREE.Mesh(new THREE.CylinderGeometry(0.17 * s, 0.18 * s, 0.26 * s, 8), accMat);
    helm.position.y = 1.1 * s;
    const plume = new THREE.Mesh(new THREE.BoxGeometry(0.06 * s, 0.14 * s, 0.22 * s), mat('#ef4444'));
    plume.position.set(0, 1.26 * s, -0.02 * s);
    g.add(helm, plume);
  } else if (opts.hat === 'cap') {
    const cap = new THREE.Mesh(new THREE.ConeGeometry(0.19 * s, 0.22 * s, 8), accMat);
    cap.position.y = 1.2 * s;
    g.add(cap);
  } else if (opts.hat === 'witch') {
    const brim = new THREE.Mesh(new THREE.CylinderGeometry(0.32 * s, 0.32 * s, 0.04 * s, 12), bodyMat);
    brim.position.y = 1.19 * s;
    const cone = new THREE.Mesh(new THREE.ConeGeometry(0.18 * s, 0.42 * s, 10), bodyMat);
    cone.position.y = 1.4 * s;
    cone.rotation.z = -0.1;
    g.add(brim, cone);
  } else if (opts.hat === 'crown' || opts.hat === 'tiara') {
    const crown = new THREE.Mesh(new THREE.CylinderGeometry(0.17 * s, 0.15 * s, 0.12 * s, 6), mat('#facc15', { metal: 0.7 }));
    crown.position.y = 1.21 * s;
    g.add(crown);
  } else if (opts.hat === 'hood') {
    const hood = new THREE.Mesh(new THREE.SphereGeometry(0.19 * s, 8, 8), bodyMat);
    hood.position.set(0, 1.08 * s, -0.02 * s);
    g.add(hood);
  } else if (opts.hat === 'horns') {
    const hGeo = new THREE.ConeGeometry(0.05 * s, 0.22 * s, 6);
    const lh = new THREE.Mesh(hGeo, mat('#e2e8f0'));
    lh.position.set(-0.15 * s, 1.21 * s, 0);
    lh.rotation.z = 0.55;
    const rh = new THREE.Mesh(hGeo, mat('#e2e8f0'));
    rh.position.set(0.15 * s, 1.21 * s, 0);
    rh.rotation.z = -0.55;
    g.add(lh, rh);
  } else if (opts.hat === 'flowers') {
    const wreath = new THREE.Mesh(new THREE.TorusGeometry(0.16 * s, 0.04 * s, 6, 10), mat('#22c55e'));
    wreath.rotation.x = Math.PI / 2;
    wreath.position.y = 1.18 * s;
    g.add(wreath);
  }

  // Escudo
  if (opts.shield) {
    const shield = new THREE.Mesh(new THREE.CylinderGeometry(0.22 * s, 0.18 * s, 0.05 * s, 6), accMat);
    shield.rotation.x = Math.PI / 2;
    shield.position.set(-0.36 * s, 0.62 * s, 0.1 * s);
    g.add(shield);
  }

  // Arma
  if (opts.weapon === 'sword') {
    const blade = new THREE.Mesh(new THREE.BoxGeometry(0.05 * s, 0.55 * s, 0.03 * s), mat('#e2e8f0', { metal: 0.8 }));
    blade.position.set(0.35 * s, 0.75 * s, 0.24 * s);
    blade.rotation.x = 0.5;
    const hilt = new THREE.Mesh(new THREE.BoxGeometry(0.18 * s, 0.04 * s, 0.05 * s), mat('#f59e0b'));
    hilt.position.set(0.35 * s, 0.54 * s, 0.14 * s);
    g.add(blade, hilt);
  } else if (opts.weapon === 'staff') {
    const pole = new THREE.Mesh(new THREE.CylinderGeometry(0.03 * s, 0.03 * s, 1.25 * s, 6), mat('#78350f'));
    pole.position.set(0.35 * s, 0.65 * s, 0.12 * s);
    const orb = new THREE.Mesh(new THREE.OctahedronGeometry(0.11 * s), mat(accent, { emissive: accent }));
    orb.position.set(0.35 * s, 1.3 * s, 0.12 * s);
    g.add(pole, orb);
  } else if (opts.weapon === 'axe') {
    const pole = new THREE.Mesh(new THREE.CylinderGeometry(0.035 * s, 0.035 * s, 1.05 * s, 6), mat('#78350f'));
    pole.position.set(0.35 * s, 0.68 * s, 0.14 * s);
    const headAxe = new THREE.Mesh(new THREE.BoxGeometry(0.24 * s, 0.22 * s, 0.05 * s), mat('#cbd5e1', { metal: 0.75 }));
    headAxe.position.set(0.42 * s, 1.08 * s, 0.14 * s);
    g.add(pole, headAxe);
  } else if (opts.weapon === 'bow') {
    const bow = new THREE.Mesh(new THREE.TorusGeometry(0.28 * s, 0.025 * s, 6, 12, Math.PI), mat('#92400e'));
    bow.rotation.z = -Math.PI / 2;
    bow.position.set(0.34 * s, 0.68 * s, 0.18 * s);
    g.add(bow);
  } else if (opts.weapon === 'dagger') {
    const d = new THREE.Mesh(new THREE.ConeGeometry(0.04 * s, 0.28 * s, 4), mat('#e2e8f0', { metal: 0.7 }));
    d.position.set(0.34 * s, 0.6 * s, 0.2 * s);
    d.rotation.x = Math.PI / 2;
    g.add(d);
  } else if (opts.weapon === 'lute') {
    const bodyL = new THREE.Mesh(new THREE.SphereGeometry(0.16 * s, 8, 8), mat('#b45309'));
    bodyL.scale.set(1, 1.2, 0.45);
    bodyL.position.set(0.12 * s, 0.56 * s, 0.2 * s);
    const neck = new THREE.Mesh(new THREE.BoxGeometry(0.05 * s, 0.35 * s, 0.04 * s), mat('#78350f'));
    neck.position.set(0.28 * s, 0.75 * s, 0.2 * s);
    neck.rotation.z = -0.5;
    g.add(bodyL, neck);
  }
}

export function buildMiniatureMesh(modelId: string, overrideColor?: string): THREE.Group {
  const spec = MINIATURES_CATALOG.find((m) => m.id === modelId) ?? MINIATURES_CATALOG[0];
  const primary = overrideColor ?? spec.primaryColor;
  const accent = spec.accentColor;
  const g = new THREE.Group();

  switch (spec.kind) {
    case 'knight':
      addHumanoid(g, primary, accent, { hat: 'helm', weapon: 'sword', shield: true, cape: true });
      break;
    case 'soldier':
      addHumanoid(g, primary, accent, { hat: 'cap', weapon: 'sword', shield: true });
      break;
    case 'druid':
      addHumanoid(g, primary, accent, { hat: 'flowers', robe: true, weapon: 'staff' });
      break;
    case 'nomad':
      addHumanoid(g, primary, accent, { hat: 'hood', weapon: 'bow', cape: true });
      break;
    case 'peasant':
      addHumanoid(g, primary, accent, { hat: 'none', weapon: 'none' });
      break;
    case 'witch':
      addHumanoid(g, primary, accent, { hat: 'witch', robe: true, weapon: 'staff' });
      break;
    case 'bard':
      addHumanoid(g, primary, accent, { hat: 'cap', weapon: 'lute', cape: true });
      break;
    case 'king':
      addHumanoid(g, primary, accent, { hat: 'crown', robe: true, weapon: 'sword', cape: true });
      break;
    case 'queen':
      addHumanoid(g, primary, accent, { hat: 'tiara', robe: true, weapon: 'staff', cape: true });
      break;
    case 'rogue':
      addHumanoid(g, primary, accent, { hat: 'hood', weapon: 'dagger', cape: true });
      break;
    case 'sorcerer':
      addHumanoid(g, primary, accent, { hat: 'none', robe: true, weapon: 'staff', cape: true, emissive: accent });
      break;
    case 'wizard':
      addHumanoid(g, primary, accent, { hat: 'witch', robe: true, weapon: 'staff', cape: true });
      break;
    case 'paladin':
      addHumanoid(g, primary, accent, { hat: 'helm', weapon: 'sword', shield: true, cape: true, emissive: accent });
      break;
    case 'barbarian':
      addHumanoid(g, primary, accent, { hat: 'horns', weapon: 'axe', scale: 1.08 });
      break;

    // Criaturas
    case 'dragon': {
      const m = mat(primary, { rough: 0.45 });
      const acc = mat(accent, { metal: 0.4 });
      const body = new THREE.Mesh(new THREE.BoxGeometry(0.55, 0.42, 0.95), m);
      body.position.y = 0.45;
      const neck = new THREE.Mesh(new THREE.BoxGeometry(0.24, 0.55, 0.24), m);
      neck.position.set(0, 0.82, 0.46);
      neck.rotation.x = 0.4;
      const head = new THREE.Mesh(new THREE.BoxGeometry(0.32, 0.24, 0.42), m);
      head.position.set(0, 1.06, 0.65);
      const wingGeo = new THREE.BoxGeometry(0.85, 0.04, 0.55);
      const lw = new THREE.Mesh(wingGeo, acc);
      lw.position.set(-0.62, 0.72, -0.05);
      lw.rotation.z = 0.45;
      const rw = new THREE.Mesh(wingGeo, acc);
      rw.position.set(0.62, 0.72, -0.05);
      rw.rotation.z = -0.45;
      const tail = new THREE.Mesh(new THREE.ConeGeometry(0.14, 0.85, 6), m);
      tail.rotation.x = -Math.PI / 2.2;
      tail.position.set(0, 0.35, -0.78);
      g.add(body, neck, head, lw, rw, tail);
      break;
    }
    case 'golem': {
      const rock = mat(primary, { rough: 0.9 });
      const core = mat(accent, { emissive: accent });
      const torso = new THREE.Mesh(new THREE.DodecahedronGeometry(0.48), rock);
      torso.position.y = 0.75;
      const head = new THREE.Mesh(new THREE.BoxGeometry(0.28, 0.26, 0.26), rock);
      head.position.y = 1.25;
      const chestCore = new THREE.Mesh(new THREE.OctahedronGeometry(0.15), core);
      chestCore.position.set(0, 0.78, 0.38);
      const armGeo = new THREE.BoxGeometry(0.24, 0.68, 0.24);
      const la = new THREE.Mesh(armGeo, rock);
      la.position.set(-0.56, 0.62, 0.05);
      const ra = new THREE.Mesh(armGeo, rock);
      ra.position.set(0.56, 0.62, 0.05);
      const legGeo = new THREE.BoxGeometry(0.22, 0.42, 0.24);
      const ll = new THREE.Mesh(legGeo, rock);
      ll.position.set(-0.2, 0.21, 0);
      const rl = new THREE.Mesh(legGeo, rock);
      rl.position.set(0.2, 0.21, 0);
      g.add(torso, head, chestCore, la, ra, ll, rl);
      break;
    }
    case 'bee': {
      const yellow = mat(primary);
      const dark = mat(accent);
      const wingM = mat('#e0f2fe', { opacity: 0.65 });
      const thorax = new THREE.Mesh(new THREE.SphereGeometry(0.26, 10, 8), dark);
      thorax.position.y = 0.68;
      const abd = new THREE.Mesh(new THREE.SphereGeometry(0.32, 10, 8), yellow);
      abd.scale.set(1, 0.9, 1.35);
      abd.position.set(0, 0.62, -0.4);
      const wGeo = new THREE.BoxGeometry(0.6, 0.02, 0.28);
      const lw = new THREE.Mesh(wGeo, wingM);
      lw.position.set(-0.42, 0.92, 0);
      lw.rotation.z = 0.35;
      const rw = new THREE.Mesh(wGeo, wingM);
      rw.position.set(0.42, 0.92, 0);
      rw.rotation.z = -0.35;
      g.add(thorax, abd, lw, rw);
      break;
    }
    case 'cobra': {
      const m = mat(primary);
      const acc = mat(accent, { emissive: accent });
      const baseCoil = new THREE.Mesh(new THREE.TorusGeometry(0.32, 0.11, 8, 14), m);
      baseCoil.rotation.x = Math.PI / 2;
      baseCoil.position.y = 0.12;
      const spine = new THREE.Mesh(new THREE.CylinderGeometry(0.11, 0.14, 0.78, 8), m);
      spine.position.y = 0.52;
      const hood = new THREE.Mesh(new THREE.CylinderGeometry(0.32, 0.14, 0.42, 6), acc);
      hood.scale.set(1.2, 1, 0.4);
      hood.position.y = 0.85;
      const head = new THREE.Mesh(new THREE.BoxGeometry(0.22, 0.16, 0.28), m);
      head.position.set(0, 1.02, 0.12);
      g.add(baseCoil, spine, hood, head);
      break;
    }
    case 'bat': {
      const m = mat(primary);
      const eye = mat(accent, { emissive: accent });
      const body = new THREE.Mesh(new THREE.SphereGeometry(0.28, 10, 8), m);
      body.position.y = 0.75;
      const pupil = new THREE.Mesh(new THREE.SphereGeometry(0.13, 8, 8), eye);
      pupil.position.set(0, 0.78, 0.22);
      const wGeo = new THREE.BoxGeometry(0.65, 0.03, 0.36);
      const lw = new THREE.Mesh(wGeo, m);
      lw.position.set(-0.46, 0.82, 0);
      lw.rotation.z = 0.35;
      const rw = new THREE.Mesh(wGeo, m);
      rw.position.set(0.46, 0.82, 0);
      rw.rotation.z = -0.35;
      g.add(body, pupil, lw, rw);
      break;
    }
    case 'mimic': {
      const wood = mat(primary);
      const gold = mat('#facc15', { metal: 0.7 });
      const tongue = mat(accent);
      const base = new THREE.Mesh(new THREE.BoxGeometry(0.75, 0.35, 0.52), wood);
      base.position.y = 0.2;
      const lid = new THREE.Mesh(new THREE.BoxGeometry(0.76, 0.26, 0.52), wood);
      lid.position.set(0, 0.55, -0.16);
      lid.rotation.x = -0.65;
      const trim = new THREE.Mesh(new THREE.BoxGeometry(0.78, 0.07, 0.54), gold);
      trim.position.y = 0.36;
      const tng = new THREE.Mesh(new THREE.BoxGeometry(0.22, 0.06, 0.45), tongue);
      tng.position.set(0, 0.38, 0.3);
      tng.rotation.x = 0.25;
      g.add(base, lid, trim, tng);
      break;
    }
    case 'wolf': {
      const fur = mat(primary);
      const body = new THREE.Mesh(new THREE.BoxGeometry(0.36, 0.32, 0.78), fur);
      body.position.y = 0.45;
      const head = new THREE.Mesh(new THREE.BoxGeometry(0.26, 0.24, 0.34), fur);
      head.position.set(0, 0.65, 0.45);
      const snout = new THREE.Mesh(new THREE.BoxGeometry(0.14, 0.12, 0.22), mat(accent));
      snout.position.set(0, 0.6, 0.66);
      const legGeo = new THREE.BoxGeometry(0.1, 0.32, 0.1);
      for (const [lx, lz] of [[-0.12, 0.28], [0.12, 0.28], [-0.12, -0.28], [0.12, -0.28]]) {
        const leg = new THREE.Mesh(legGeo, fur);
        leg.position.set(lx, 0.16, lz);
        g.add(leg);
      }
      g.add(body, head, snout);
      break;
    }
    case 'spider': {
      const m = mat(primary);
      const eye = mat(accent, { emissive: accent });
      const abd = new THREE.Mesh(new THREE.SphereGeometry(0.34, 10, 8), m);
      abd.position.set(0, 0.42, -0.22);
      const ceph = new THREE.Mesh(new THREE.SphereGeometry(0.22, 8, 8), m);
      ceph.position.set(0, 0.38, 0.22);
      const e1 = new THREE.Mesh(new THREE.SphereGeometry(0.05, 6, 6), eye);
      e1.position.set(-0.07, 0.44, 0.4);
      const e2 = new THREE.Mesh(new THREE.SphereGeometry(0.05, 6, 6), eye);
      e2.position.set(0.07, 0.44, 0.4);
      g.add(abd, ceph, e1, e2);
      for (let i = 0; i < 4; i++) {
        for (const side of [-1, 1]) {
          const leg = new THREE.Mesh(new THREE.CylinderGeometry(0.03, 0.02, 0.65, 5), m);
          leg.position.set(side * 0.42, 0.25, (i - 1.5) * 0.16);
          leg.rotation.z = side * 0.95;
          g.add(leg);
        }
      }
      break;
    }
    case 'owlbear': {
      const fur = mat(primary);
      const beak = mat(accent);
      const torso = new THREE.Mesh(new THREE.SphereGeometry(0.42, 10, 8), fur);
      torso.scale.set(1, 1.25, 0.9);
      torso.position.y = 0.62;
      const head = new THREE.Mesh(new THREE.SphereGeometry(0.26, 10, 8), beak);
      head.position.y = 1.14;
      const snout = new THREE.Mesh(new THREE.ConeGeometry(0.08, 0.16, 4), mat('#f59e0b'));
      snout.rotation.x = Math.PI / 2;
      snout.position.set(0, 1.12, 0.26);
      g.add(torso, head, snout);
      break;
    }
    case 'fire_elem':
    case 'earth_elem': {
      const m = mat(primary, { emissive: spec.kind === 'fire_elem' ? primary : undefined, rough: 0.85 });
      const core = mat(accent, { emissive: accent });
      const body = new THREE.Mesh(new THREE.ConeGeometry(0.44, 1.25, 7), m);
      body.position.y = 0.65;
      const orb = new THREE.Mesh(new THREE.OctahedronGeometry(0.24), core);
      orb.position.set(0, 0.88, 0.12);
      g.add(body, orb);
      break;
    }
    case 'skeleton':
      addHumanoid(g, primary, accent, { hat: 'none', weapon: 'sword', shield: true, skin: '#f8fafc' });
      break;
    case 'zombie':
      addHumanoid(g, primary, accent, { hat: 'none', weapon: 'none', skin: '#65a30d' });
      break;
    case 'ghost': {
      const m = mat(primary, { emissive: primary, opacity: 0.72 });
      const body = new THREE.Mesh(new THREE.ConeGeometry(0.35, 1.15, 10), m);
      body.position.y = 0.68;
      const head = new THREE.Mesh(new THREE.SphereGeometry(0.2, 10, 8), mat(accent, { emissive: accent, opacity: 0.8 }));
      head.position.y = 1.12;
      g.add(body, head);
      break;
    }
    case 'ooze': {
      const cube = new THREE.Mesh(new THREE.BoxGeometry(0.85, 0.85, 0.85), mat(primary, { opacity: 0.72, emissive: primary }));
      cube.position.y = 0.44;
      const skull = new THREE.Mesh(new THREE.SphereGeometry(0.16, 8, 8), mat('#f8fafc'));
      skull.position.set(0.08, 0.45, 0);
      g.add(cube, skull);
      break;
    }
    case 'griffin': {
      const fur = mat(primary);
      const wingM = mat(accent);
      const body = new THREE.Mesh(new THREE.BoxGeometry(0.4, 0.35, 0.75), fur);
      body.position.y = 0.48;
      const head = new THREE.Mesh(new THREE.SphereGeometry(0.2, 8, 8), wingM);
      head.position.set(0, 0.78, 0.38);
      const wGeo = new THREE.BoxGeometry(0.7, 0.04, 0.4);
      const lw = new THREE.Mesh(wGeo, wingM);
      lw.position.set(-0.48, 0.74, 0);
      lw.rotation.z = 0.4;
      const rw = new THREE.Mesh(wGeo, wingM);
      rw.position.set(0.48, 0.74, 0);
      rw.rotation.z = -0.4;
      g.add(body, head, lw, rw);
      break;
    }
    case 'hydra': {
      const m = mat(primary);
      const acc = mat(accent);
      const body = new THREE.Mesh(new THREE.SphereGeometry(0.44, 10, 8), m);
      body.scale.set(1.1, 0.7, 1.3);
      body.position.y = 0.35;
      g.add(body);
      for (const ox of [-0.26, 0, 0.26]) {
        const neck = new THREE.Mesh(new THREE.CylinderGeometry(0.08, 0.11, 0.75, 6), m);
        neck.position.set(ox, 0.75, 0.22);
        neck.rotation.z = -ox * 0.6;
        const hd = new THREE.Mesh(new THREE.BoxGeometry(0.18, 0.15, 0.25), acc);
        hd.position.set(ox * 1.4, 1.12, 0.3);
        g.add(neck, hd);
      }
      break;
    }
    case 'treant': {
      const bark = mat(primary, { rough: 0.95 });
      const leaf = mat(accent, { rough: 0.85 });
      const trunk = new THREE.Mesh(new THREE.CylinderGeometry(0.24, 0.34, 1.0, 7), bark);
      trunk.position.y = 0.5;
      const crown = new THREE.Mesh(new THREE.DodecahedronGeometry(0.55), leaf);
      crown.position.y = 1.22;
      g.add(trunk, crown);
      break;
    }

    // Rivales
    case 'goblin':
      addHumanoid(g, primary, accent, { scale: 0.76, hat: 'none', weapon: 'dagger', shield: true, skin: '#22c55e' });
      break;
    case 'goblin_archer':
      addHumanoid(g, primary, accent, { scale: 0.76, hat: 'hood', weapon: 'bow', skin: '#22c55e' });
      break;
    case 'orc':
      addHumanoid(g, primary, accent, { scale: 1.08, hat: 'none', weapon: 'axe', shield: true, skin: '#4d7c0f' });
      break;
    case 'orc_chief':
      addHumanoid(g, primary, accent, { scale: 1.15, hat: 'horns', weapon: 'axe', cape: true, skin: '#3f6212' });
      break;
    case 'ogre':
      addHumanoid(g, primary, accent, { scale: 1.35, hat: 'none', weapon: 'axe', skin: '#ca8a04' });
      break;
    case 'troll':
      addHumanoid(g, primary, accent, { scale: 1.32, hat: 'none', weapon: 'none', skin: '#059669' });
      break;
    case 'kobold':
      addHumanoid(g, primary, accent, { scale: 0.72, hat: 'horns', weapon: 'dagger', skin: '#d97706' });
      break;
    case 'bandit':
      addHumanoid(g, primary, accent, { hat: 'hood', weapon: 'sword' });
      break;
    case 'bandit_captain':
      addHumanoid(g, primary, accent, { hat: 'cap', weapon: 'sword', dagger: false, cape: true } as never);
      break;
    case 'cultist':
      addHumanoid(g, primary, accent, { hat: 'hood', robe: true, weapon: 'dagger' });
      break;
    case 'fanatic':
      addHumanoid(g, primary, accent, { hat: 'hood', robe: true, weapon: 'dagger', emissive: accent });
      break;
    case 'guard':
      addHumanoid(g, primary, accent, { hat: 'helm', weapon: 'sword', shield: true });
      break;
    case 'assassin':
      addHumanoid(g, primary, accent, { hat: 'hood', weapon: 'dagger', cape: true });
      break;
    case 'necromancer':
      addHumanoid(g, primary, accent, { hat: 'hood', robe: true, weapon: 'staff', emissive: accent });
      break;
    case 'lich':
      addHumanoid(g, primary, accent, { hat: 'crown', robe: true, weapon: 'staff', cape: true, skin: '#cbd5e1', emissive: accent });
      break;
    case 'death_knight':
      addHumanoid(g, primary, accent, { hat: 'helm', weapon: 'sword', shield: true, cape: true, emissive: accent });
      break;
  }

  return g;
}
