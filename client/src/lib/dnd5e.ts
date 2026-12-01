import type { ClassResource, CompendiumEntry, SpellEntry, SpellSlotLevel } from './protocol';

export type AbilityKey = 'STR' | 'DEX' | 'CON' | 'INT' | 'WIS' | 'CHA';

export interface SkillDef {
  id: string;
  name: string;
  ability: AbilityKey;
}

export const SKILLS_5E: SkillDef[] = [
  { id: 'acrobatics', name: 'Acrobacias', ability: 'DEX' },
  { id: 'athletics', name: 'Atletismo', ability: 'STR' },
  { id: 'arcana', name: 'C. Arcano', ability: 'INT' },
  { id: 'deception', name: 'Engaño', ability: 'CHA' },
  { id: 'history', name: 'Historia', ability: 'INT' },
  { id: 'performance', name: 'Interpretación', ability: 'CHA' },
  { id: 'intimidation', name: 'Intimidación', ability: 'CHA' },
  { id: 'investigation', name: 'Investigación', ability: 'INT' },
  { id: 'sleight_of_hand', name: 'Juego de Manos', ability: 'DEX' },
  { id: 'medicine', name: 'Medicina', ability: 'WIS' },
  { id: 'nature', name: 'Naturaleza', ability: 'INT' },
  { id: 'perception', name: 'Percepción', ability: 'WIS' },
  { id: 'insight', name: 'Perspicacia', ability: 'WIS' },
  { id: 'persuasion', name: 'Persuasión', ability: 'CHA' },
  { id: 'religion', name: 'Religión', ability: 'INT' },
  { id: 'stealth', name: 'Sigilo', ability: 'DEX' },
  { id: 'survival', name: 'Supervivencia', ability: 'WIS' },
  { id: 'animal_handling', name: 'Trato Animales', ability: 'WIS' },
];

export interface RaceDef {
  id: string;
  name: string;
  bonuses: Partial<Record<AbilityKey, number>>;
  freeAbilityChoices?: number;
  racialSkills?: string[];
  extraSkillChoices?: number;
  speed: number;
  darkvisionFt: number;
  traits: string;
}

export const RACES_5E: RaceDef[] = [
  {
    id: 'human',
    name: 'Humano',
    bonuses: { STR: 1, DEX: 1, CON: 1, INT: 1, WIS: 1, CHA: 1 },
    speed: 30,
    darkvisionFt: 0,
    traits: 'Versatilidad Humana (+1 a todas las características). Idioma común + 1 idioma adicional.',
  },
  {
    id: 'variant_human',
    name: 'Humano (Variante)',
    bonuses: {},
    freeAbilityChoices: 2,
    extraSkillChoices: 1,
    speed: 30,
    darkvisionFt: 0,
    traits: '+1 a dos características a elección, 1 competencia en habilidad a elección y 1 Dote inicial.',
  },
  {
    id: 'high_elf',
    name: 'Alto Elfo',
    bonuses: { DEX: 2, INT: 1 },
    racialSkills: ['perception'],
    speed: 30,
    darkvisionFt: 60,
    traits: 'Visión en la oscuridad 60 ft, Sentidos Agudos (Percepción), Linaje Feérico, Trance, Truco de Mago.',
  },
  {
    id: 'wood_elf',
    name: 'Elfo de los Bosques',
    bonuses: { DEX: 2, WIS: 1 },
    racialSkills: ['perception'],
    speed: 35,
    darkvisionFt: 60,
    traits: 'Visión en la oscuridad 60 ft, Pies Ligeros (35 ft), Máscara de la Espesura, Sentidos Agudos.',
  },
  {
    id: 'drow',
    name: 'Elfo Oscuro (Drow)',
    bonuses: { DEX: 2, CHA: 1 },
    racialSkills: ['perception'],
    speed: 30,
    darkvisionFt: 120,
    traits: 'Visión en la oscuridad superior 120 ft, Magia Drow (Luces Danzantes), Sensibilidad a la Luz Solar.',
  },
  {
    id: 'hill_dwarf',
    name: 'Enano de las Colinas',
    bonuses: { CON: 2, WIS: 1 },
    speed: 25,
    darkvisionFt: 60,
    traits: 'Visión en la oscuridad 60 ft, Resistencia Enana (veneno), Aguante Enano (+1 PG/nivel).',
  },
  {
    id: 'mountain_dwarf',
    name: 'Enano de las Montañas',
    bonuses: { CON: 2, STR: 2 },
    speed: 25,
    darkvisionFt: 60,
    traits: 'Visión en la oscuridad 60 ft, Entrenamiento en Armaduras (ligera y media), Resistencia Enana.',
  },
  {
    id: 'lightfoot_halfling',
    name: 'Mediano Piesligeros',
    bonuses: { DEX: 2, CHA: 1 },
    speed: 25,
    darkvisionFt: 0,
    traits: 'Afortunado (repite 1s naturales), Valiente, Sigilo Natural (esconderse tras criaturas medianas).',
  },
  {
    id: 'stout_halfling',
    name: 'Mediano Fornido',
    bonuses: { DEX: 2, CON: 1 },
    speed: 25,
    darkvisionFt: 0,
    traits: 'Afortunado, Valiente, Resistencia Fornida (ventaja y resistencia contra veneno).',
  },
  {
    id: 'dragonborn',
    name: 'Dracónido',
    bonuses: { STR: 2, CHA: 1 },
    speed: 30,
    darkvisionFt: 0,
    traits: 'Linaje Dracónico, Arma de Aliento (2d6 elemental según antepasado), Resistencia elemental.',
  },
  {
    id: 'rock_gnome',
    name: 'Gnomo de las Rocas',
    bonuses: { INT: 2, CON: 1 },
    speed: 25,
    darkvisionFt: 60,
    traits: 'Visión en la oscuridad 60 ft, Astucia Gnoma, Conocimiento de Artífice y Manitas.',
  },
  {
    id: 'forest_gnome',
    name: 'Gnomo de los Bosques',
    bonuses: { INT: 2, DEX: 1 },
    speed: 25,
    darkvisionFt: 60,
    traits: 'Visión en la oscuridad 60 ft, Astucia Gnoma, Ilusionista Natural (Ilusión Menor) y Hablar con Bestias.',
  },
  {
    id: 'half_elf',
    name: 'Semielfo',
    bonuses: { CHA: 2 },
    freeAbilityChoices: 2,
    extraSkillChoices: 2,
    speed: 30,
    darkvisionFt: 60,
    traits: 'Visión en la oscuridad 60 ft, Linaje Feérico, +1 a dos atributos y +2 habilidades a elección.',
  },
  {
    id: 'half_orc',
    name: 'Semiorco',
    bonuses: { STR: 2, CON: 1 },
    racialSkills: ['intimidation'],
    speed: 30,
    darkvisionFt: 60,
    traits: 'Visión en la oscuridad 60 ft, Amenazador (Intimidación), Aguante Implacable, Ataques Salvajes.',
  },
  {
    id: 'tiefling',
    name: 'Tiefling',
    bonuses: { CHA: 2, INT: 1 },
    speed: 30,
    darkvisionFt: 60,
    traits: 'Visión en la oscuridad 60 ft, Resistencia Infernal (Fuego), Legado Infernal (Taumaturgia).',
  },
  {
    id: 'aasimar',
    name: 'Aasimar',
    bonuses: { CHA: 2, WIS: 1 },
    speed: 30,
    darkvisionFt: 60,
    traits: 'Visión en la oscuridad 60 ft, Resistencia Celestial (necrótico/radiante), Manos Sanadoras.',
  },
  {
    id: 'goliath',
    name: 'Goliat',
    bonuses: { STR: 2, CON: 1 },
    racialSkills: ['athletics'],
    speed: 30,
    darkvisionFt: 0,
    traits: 'Atleta Natural (Atletismo), Aguante de la Piedra (reduce 1d12+CON daño 1/descanso), Resistencia al frío.',
  },
  {
    id: 'tabaxi',
    name: 'Tabaxi',
    bonuses: { DEX: 2, CHA: 1 },
    racialSkills: ['perception', 'stealth'],
    speed: 30,
    darkvisionFt: 60,
    traits: 'Agilidad Felina (dobla velocidad 1 turno), Garras de Gato (trepar 20 ft), Sentidos Felinos.',
  },
  {
    id: 'firbolg',
    name: 'Firbolg',
    bonuses: { WIS: 2, STR: 1 },
    speed: 30,
    darkvisionFt: 0,
    traits: 'Magia Firbolg (Detectar Magia, Disfrazarse), Paso Oculto (invisible como acción adicional), Habla del Bosque.',
  },
  {
    id: 'genasi_fire',
    name: 'Genasi de Fuego',
    bonuses: { CON: 2, INT: 1 },
    speed: 30,
    darkvisionFt: 60,
    traits: 'Visión en la oscuridad 60 ft, Resistencia al Fuego, Alcanzar la Llama (Producir Llama / Manos Ardientes).',
  },
  {
    id: 'tortle',
    name: 'Tortle',
    bonuses: { STR: 2, WIS: 1 },
    racialSkills: ['survival'],
    speed: 30,
    darkvisionFt: 0,
    traits: 'Armadura Natural (CA base 17 fija), Contener la Respiración (1 h), Garras (1d4 cortante), Retirarse al Caparazón.',
  },
];

export interface BackgroundDef {
  id: string;
  name: string;
  skills: string[];
  gp: number;
  feature?: string;
}

export const BACKGROUNDS_5E: BackgroundDef[] = [
  { id: 'acolyte', name: 'Acólito', skills: ['insight', 'religion'], gp: 15, feature: 'Refugio de los Fieles' },
  { id: 'outlander', name: 'Forastero', skills: ['athletics', 'survival'], gp: 10, feature: 'Vagabundo (orientación y forrajeo)' },
  { id: 'criminal', name: 'Criminal', skills: ['deception', 'stealth'], gp: 15, feature: 'Contacto Criminal' },
  { id: 'folk_hero', name: 'Héroe del Pueblo', skills: ['animal_handling', 'survival'], gp: 10, feature: 'Hospitalidad Rústica' },
  { id: 'noble', name: 'Noble', skills: ['history', 'persuasion'], gp: 25, feature: 'Posición de Privilegio' },
  { id: 'sage', name: 'Sabio', skills: ['arcana', 'history'], gp: 10, feature: 'Investigador' },
  { id: 'soldier', name: 'Soldado', skills: ['athletics', 'intimidation'], gp: 10, feature: 'Rango Militar' },
  { id: 'charlatan', name: 'Charlatán', skills: ['deception', 'sleight_of_hand'], gp: 15, feature: 'Identidad Falsa' },
  { id: 'entertainer', name: 'Artista', skills: ['acrobatics', 'performance'], gp: 15, feature: 'Por Demanda Popular' },
  { id: 'hermit', name: 'Ermitaño', skills: ['medicine', 'religion'], gp: 5, feature: 'Descubrimiento' },
  { id: 'guild_artisan', name: 'Artesano Gremial', skills: ['insight', 'persuasion'], gp: 15, feature: 'Miembro del Gremio' },
  { id: 'sailor', name: 'Marinero', skills: ['athletics', 'perception'], gp: 10, feature: 'Pasaje en Barco' },
  { id: 'urchin', name: 'Huérfano', skills: ['sleight_of_hand', 'stealth'], gp: 10, feature: 'Secretos de la Ciudad' },
  { id: 'investigator', name: 'Investigador', skills: ['insight', 'investigation'], gp: 15, feature: 'Oído Oficial' },
];

export type CasterType = 'none' | 'full' | 'half' | 'pact';

export interface ClassDef {
  id: string;
  name: string;
  hitDie: number;
  saves: AbilityKey[];
  casterType: CasterType;
  spellAbility: '' | AbilityKey;
  skillCount: number;
  allowedSkills: string[];
  subclasses: string[];
  defaultColor: string;
}

const ALL_SKILL_IDS = SKILLS_5E.map((s) => s.id);

export const CLASSES_5E: ClassDef[] = [
  {
    id: 'barbarian',
    name: 'Bárbaro',
    hitDie: 12,
    saves: ['STR', 'CON'],
    casterType: 'none',
    spellAbility: '',
    skillCount: 2,
    allowedSkills: ['animal_handling', 'athletics', 'intimidation', 'nature', 'perception', 'survival'],
    subclasses: ['Berserker', 'Guerrero Totémico', 'Fanático (Zealot)', 'Guardia Ancestral'],
    defaultColor: '#dc2626',
  },
  {
    id: 'bard',
    name: 'Bardo',
    hitDie: 8,
    saves: ['DEX', 'CHA'],
    casterType: 'full',
    spellAbility: 'CHA',
    skillCount: 3,
    allowedSkills: ALL_SKILL_IDS,
    subclasses: ['Colegio del Conocimiento', 'Colegio del Valor', 'Colegio de la Elocuencia', 'Colegio de las Espadas'],
    defaultColor: '#db2777',
  },
  {
    id: 'cleric',
    name: 'Clérigo',
    hitDie: 8,
    saves: ['WIS', 'CHA'],
    casterType: 'full',
    spellAbility: 'WIS',
    skillCount: 2,
    allowedSkills: ['history', 'insight', 'medicine', 'persuasion', 'religion'],
    subclasses: ['Dominio de la Vida', 'Dominio de la Luz', 'Dominio de la Guerra', 'Dominio de la Tempestad', 'Dominio de la Tumba'],
    defaultColor: '#eab308',
  },
  {
    id: 'druid',
    name: 'Druida',
    hitDie: 8,
    saves: ['INT', 'WIS'],
    casterType: 'full',
    spellAbility: 'WIS',
    skillCount: 2,
    allowedSkills: ['arcana', 'animal_handling', 'insight', 'medicine', 'nature', 'perception', 'religion', 'survival'],
    subclasses: ['Círculo de la Tierra', 'Círculo de la Luna', 'Círculo de las Estrellas', 'Círculo de las Esporas'],
    defaultColor: '#16a34a',
  },
  {
    id: 'fighter',
    name: 'Guerrero',
    hitDie: 10,
    saves: ['STR', 'CON'],
    casterType: 'none',
    spellAbility: '',
    skillCount: 2,
    allowedSkills: ['acrobatics', 'animal_handling', 'athletics', 'history', 'insight', 'intimidation', 'perception', 'survival'],
    subclasses: ['Campeón', 'Maestro de Batalla', 'Caballero Arcano', 'Caballero Rúnico', 'Samurái'],
    defaultColor: '#2563eb',
  },
  {
    id: 'monk',
    name: 'Monje',
    hitDie: 8,
    saves: ['STR', 'DEX'],
    casterType: 'none',
    spellAbility: '',
    skillCount: 2,
    allowedSkills: ['acrobatics', 'athletics', 'history', 'insight', 'religion', 'stealth'],
    subclasses: ['Camino de la Mano Abierta', 'Camino de la Sombra', 'Camino de la Misericordia', 'Camino Astral'],
    defaultColor: '#0891b2',
  },
  {
    id: 'paladin',
    name: 'Paladín',
    hitDie: 10,
    saves: ['WIS', 'CHA'],
    casterType: 'half',
    spellAbility: 'CHA',
    skillCount: 2,
    allowedSkills: ['athletics', 'insight', 'intimidation', 'medicine', 'persuasion', 'religion'],
    subclasses: ['Juramento de Devoción', 'Juramento de Venganza', 'Juramento de los Antiguos', 'Rompejuramentos'],
    defaultColor: '#f59e0b',
  },
  {
    id: 'ranger',
    name: 'Explorador',
    hitDie: 10,
    saves: ['STR', 'DEX'],
    casterType: 'half',
    spellAbility: 'WIS',
    skillCount: 3,
    allowedSkills: ['animal_handling', 'athletics', 'insight', 'investigation', 'nature', 'perception', 'stealth', 'survival'],
    subclasses: ['Cazador', 'Señor de las Bestias', 'Acechador de la Penumbra', 'Caminante Feérico'],
    defaultColor: '#15803d',
  },
  {
    id: 'rogue',
    name: 'Pícaro',
    hitDie: 8,
    saves: ['DEX', 'INT'],
    casterType: 'none',
    spellAbility: '',
    skillCount: 4,
    allowedSkills: ['acrobatics', 'athletics', 'deception', 'insight', 'intimidation', 'investigation', 'perception', 'performance', 'persuasion', 'sleight_of_hand', 'stealth'],
    subclasses: ['Ladrón', 'Asesino', 'Bribón Arcano', 'Espadachín', 'Fantasma'],
    defaultColor: '#475569',
  },
  {
    id: 'sorcerer',
    name: 'Hechicero',
    hitDie: 6,
    saves: ['CON', 'CHA'],
    casterType: 'full',
    spellAbility: 'CHA',
    skillCount: 2,
    allowedSkills: ['arcana', 'deception', 'insight', 'intimidation', 'persuasion', 'religion'],
    subclasses: ['Linaje Dracónico', 'Magia Salvaje', 'Alma Divina', 'Mente Aberrante'],
    defaultColor: '#9333ea',
  },
  {
    id: 'warlock',
    name: 'Brujo',
    hitDie: 8,
    saves: ['WIS', 'CHA'],
    casterType: 'pact',
    spellAbility: 'CHA',
    skillCount: 2,
    allowedSkills: ['arcana', 'deception', 'history', 'intimidation', 'investigation', 'nature', 'religion'],
    subclasses: ['El Infernal', 'El Archihada', 'El Gran Antiguo', 'El Filo Maldito'],
    defaultColor: '#7e22ce',
  },
  {
    id: 'wizard',
    name: 'Mago',
    hitDie: 6,
    saves: ['INT', 'WIS'],
    casterType: 'full',
    spellAbility: 'INT',
    skillCount: 2,
    allowedSkills: ['arcana', 'history', 'insight', 'investigation', 'medicine', 'religion'],
    subclasses: ['Escuela de Evocación', 'Escuela de Abjuración', 'Escuela de Adivinación', 'Canto de la Hoja'],
    defaultColor: '#3b82f6',
  },
  {
    id: 'artificer',
    name: 'Artífice',
    hitDie: 8,
    saves: ['CON', 'INT'],
    casterType: 'half',
    spellAbility: 'INT',
    skillCount: 2,
    allowedSkills: ['arcana', 'history', 'investigation', 'medicine', 'nature', 'perception', 'sleight_of_hand'],
    subclasses: ['Alquimista', 'Artillero', 'Herrero de Batalla', 'Armero'],
    defaultColor: '#ea580c',
  },
];

export function proficiencyForLevel(level: number): number {
  return Math.floor((Math.max(1, level) - 1) / 4) + 2;
}

export function abilityMod(score: number): number {
  return Math.floor((score - 10) / 2);
}

const FULL_CASTER_TABLE: Record<number, number[]> = {
  1: [2],
  2: [3],
  3: [4, 2],
  4: [4, 3],
  5: [4, 3, 2],
  6: [4, 3, 3],
  7: [4, 3, 3, 1],
  8: [4, 3, 3, 2],
  9: [4, 3, 3, 3, 1],
  10: [4, 3, 3, 3, 2],
  11: [4, 3, 3, 3, 2, 1],
  12: [4, 3, 3, 3, 2, 1],
  13: [4, 3, 3, 3, 2, 1, 1],
  14: [4, 3, 3, 3, 2, 1, 1],
  15: [4, 3, 3, 3, 2, 1, 1, 1],
  16: [4, 3, 3, 3, 2, 1, 1, 1],
  17: [4, 3, 3, 3, 2, 1, 1, 1, 1],
  18: [4, 3, 3, 3, 3, 1, 1, 1, 1],
  19: [4, 3, 3, 3, 3, 2, 1, 1, 1],
  20: [4, 3, 3, 3, 3, 2, 2, 1, 1],
};

export function buildSpellSlots(casterType: CasterType, level: number): SpellSlotLevel[] {
  const lvl = Math.max(1, Math.min(20, level));
  if (casterType === 'none') return [];

  if (casterType === 'pact') {
    const slotLvl = Math.min(5, Math.ceil(lvl / 2));
    const count = lvl === 1 ? 1 : lvl <= 10 ? 2 : lvl <= 16 ? 3 : 4;
    return [{ level: slotLvl, total: count, used: 0 }];
  }

  if (casterType === 'half') {
    if (lvl < 2) return [];
    const effLvl = Math.ceil(lvl / 2);
    const arr = FULL_CASTER_TABLE[effLvl] ?? [];
    return arr.map((total, idx) => ({ level: idx + 1, total, used: 0 }));
  }

  const arr = FULL_CASTER_TABLE[lvl] ?? [2];
  return arr.map((total, idx) => ({ level: idx + 1, total, used: 0 }));
}

export function buildClassResources(
  classId: string,
  level: number,
  chaMod: number
): ClassResource[] {
  const res: ClassResource[] = [];
  if (classId === 'barbarian') {
    const rages = level < 3 ? 2 : level < 6 ? 3 : level < 12 ? 4 : level < 17 ? 5 : 6;
    res.push({ id: 'res-rage', name: 'Furia', current: rages, max: rages, reset_on: 'long' });
  } else if (classId === 'monk' && level >= 2) {
    res.push({ id: 'res-ki', name: 'Puntos de Ki', current: level, max: level, reset_on: 'short' });
  } else if (classId === 'fighter') {
    res.push({ id: 'res-wind', name: 'Tomar Aliento', current: 1, max: 1, reset_on: 'short' });
    if (level >= 2) {
      const surges = level >= 17 ? 2 : 1;
      res.push({
        id: 'res-surge',
        name: 'Oleada de Acción',
        current: surges,
        max: surges,
        reset_on: 'short',
      });
    }
  } else if (classId === 'paladin') {
    const pool = level * 5;
    res.push({
      id: 'res-lay',
      name: 'Imposición de Manos',
      current: pool,
      max: pool,
      reset_on: 'long',
    });
  } else if (classId === 'bard') {
    const uses = Math.max(1, chaMod);
    res.push({
      id: 'res-bardic',
      name: 'Inspiración Bárdica',
      current: uses,
      max: uses,
      reset_on: level >= 5 ? 'short' : 'long',
    });
  } else if (classId === 'sorcerer' && level >= 2) {
    res.push({
      id: 'res-sorcery',
      name: 'Puntos de Hechicería',
      current: level,
      max: level,
      reset_on: 'long',
    });
  } else if (classId === 'druid' && level >= 2) {
    res.push({
      id: 'res-wild',
      name: 'Forma Salvaje',
      current: 2,
      max: 2,
      reset_on: 'short',
    });
  } else if (classId === 'artificer') {
    const inf = level < 2 ? 0 : level < 6 ? 2 : level < 10 ? 3 : level < 14 ? 4 : level < 18 ? 5 : 6;
    if (inf > 0) {
      res.push({
        id: 'res-infusions',
        name: 'Infusiones Activas',
        current: inf,
        max: inf,
        reset_on: 'long',
      });
    }
  }
  return res;
}

export interface ArmorPreset {
  id: string;
  name: string;
  armorType: 'none' | 'barbarian' | 'monk' | 'light' | 'medium' | 'heavy';
  baseAc: number;
  weight: number;
}

export const ARMORS_5E: ArmorPreset[] = [
  { id: 'none', name: 'Sin Armadura (10 + DES)', armorType: 'none', baseAc: 10, weight: 0 },
  { id: 'barbarian', name: 'Defensa Bárbaro (10 + DES + CON)', armorType: 'barbarian', baseAc: 10, weight: 0 },
  { id: 'monk', name: 'Defensa Monje (10 + DES + SAB)', armorType: 'monk', baseAc: 10, weight: 0 },
  { id: 'padded', name: 'Acolchada (11 + DES, desventaja Sigilo)', armorType: 'light', baseAc: 11, weight: 8 },
  { id: 'leather', name: 'Cuero (11 + DES)', armorType: 'light', baseAc: 11, weight: 10 },
  { id: 'studded', name: 'Cuero Tachonado (12 + DES)', armorType: 'light', baseAc: 12, weight: 13 },
  { id: 'hide', name: 'Pieles (12 + DES máx 2)', armorType: 'medium', baseAc: 12, weight: 12 },
  { id: 'chain_shirt', name: 'Camisote de Mallas (13 + DES máx 2)', armorType: 'medium', baseAc: 13, weight: 20 },
  { id: 'scale', name: 'Cota de Escamas (14 + DES máx 2)', armorType: 'medium', baseAc: 14, weight: 45 },
  { id: 'breastplate', name: 'Coraza (14 + DES máx 2)', armorType: 'medium', baseAc: 14, weight: 20 },
  { id: 'half_plate', name: 'Media Armadura (15 + DES máx 2)', armorType: 'medium', baseAc: 15, weight: 40 },
  { id: 'ring_mail', name: 'Cota de Anillas (14 fija)', armorType: 'heavy', baseAc: 14, weight: 40 },
  { id: 'chain_mail', name: 'Cota de Mallas (16 fija)', armorType: 'heavy', baseAc: 16, weight: 55 },
  { id: 'splint', name: 'Armadura de Bandas (17 fija)', armorType: 'heavy', baseAc: 17, weight: 60 },
  { id: 'plate', name: 'Armadura de Placas (18 fija)', armorType: 'heavy', baseAc: 18, weight: 65 },
];

export function computeArmorClass(
  armorType: string,
  baseAc: number,
  shield: boolean,
  dexScore: number,
  conScore: number,
  wisScore: number
): number {
  const dexMod = abilityMod(dexScore);
  let ac = baseAc;
  if (armorType === 'none') ac = 10 + dexMod;
  else if (armorType === 'barbarian') ac = 10 + dexMod + abilityMod(conScore);
  else if (armorType === 'monk') ac = 10 + dexMod + abilityMod(wisScore);
  else if (armorType === 'light') ac = baseAc + dexMod;
  else if (armorType === 'medium') ac = baseAc + Math.min(2, dexMod);
  else if (armorType === 'heavy') ac = baseAc;

  if (shield && armorType !== 'monk') {
    ac += 2;
  }
  return ac;
}

export interface WeaponPreset {
  id: string;
  name: string;
  dice: string;
  finesse: boolean;
  ranged: boolean;
  weight: number;
}

export const WEAPONS_5E: WeaponPreset[] = [
  { id: 'longsword', name: 'Espada Larga', dice: '1d8', finesse: false, ranged: false, weight: 3 },
  { id: 'greatsword', name: 'Mandoble', dice: '2d6', finesse: false, ranged: false, weight: 6 },
  { id: 'greataxe', name: 'Gran Hacha', dice: '1d12', finesse: false, ranged: false, weight: 7 },
  { id: 'halberd', name: 'Alabarda', dice: '1d10', finesse: false, ranged: false, weight: 6 },
  { id: 'glaive', name: 'Guja', dice: '1d10', finesse: false, ranged: false, weight: 6 },
  { id: 'pike', name: 'Pica', dice: '1d10', finesse: false, ranged: false, weight: 18 },
  { id: 'warhammer', name: 'Martillo de Guerra', dice: '1d8', finesse: false, ranged: false, weight: 2 },
  { id: 'battleaxe', name: 'Hacha de Batalla', dice: '1d8', finesse: false, ranged: false, weight: 4 },
  { id: 'morningstar', name: 'Lucero del Alba', dice: '1d8', finesse: false, ranged: false, weight: 4 },
  { id: 'flail', name: 'Mangual', dice: '1d8', finesse: false, ranged: false, weight: 2 },
  { id: 'greatclub', name: 'Garrote Grande', dice: '1d8', finesse: false, ranged: false, weight: 10 },
  { id: 'rapier', name: 'Estoque', dice: '1d8', finesse: true, ranged: false, weight: 2 },
  { id: 'scimitar', name: 'Cimitarra', dice: '1d6', finesse: true, ranged: false, weight: 3 },
  { id: 'shortsword', name: 'Espada Corta', dice: '1d6', finesse: true, ranged: false, weight: 2 },
  { id: 'whip', name: 'Látigo', dice: '1d4', finesse: true, ranged: false, weight: 3 },
  { id: 'dagger', name: 'Daga', dice: '1d4', finesse: true, ranged: false, weight: 1 },
  { id: 'spear', name: 'Lanza', dice: '1d6', finesse: false, ranged: false, weight: 3 },
  { id: 'trident', name: 'Tridente', dice: '1d6', finesse: false, ranged: false, weight: 4 },
  { id: 'javelin', name: 'Jabalina', dice: '1d6', finesse: false, ranged: false, weight: 2 },
  { id: 'handaxe', name: 'Hacha de Mano', dice: '1d6', finesse: false, ranged: false, weight: 2 },
  { id: 'quarterstaff', name: 'Bastón', dice: '1d6', finesse: false, ranged: false, weight: 4 },
  { id: 'mace', name: 'Maza', dice: '1d6', finesse: false, ranged: false, weight: 4 },
  { id: 'longbow', name: 'Arco Largo', dice: '1d8', finesse: false, ranged: true, weight: 2 },
  { id: 'shortbow', name: 'Arco Corto', dice: '1d6', finesse: false, ranged: true, weight: 2 },
  { id: 'heavy_crossbow', name: 'Ballesta Pesada', dice: '1d10', finesse: false, ranged: true, weight: 18 },
  { id: 'light_crossbow', name: 'Ballesta Ligera', dice: '1d8', finesse: false, ranged: true, weight: 5 },
  { id: 'hand_crossbow', name: 'Ballesta de Mano', dice: '1d6', finesse: false, ranged: true, weight: 3 },
  { id: 'sling', name: 'Honda', dice: '1d4', finesse: false, ranged: true, weight: 0 },
];

export interface GearPackDef {
  id: string;
  name: string;
  items: { name: string; quantity: number; weight: number }[];
}

export const GEAR_PACKS_5E: GearPackDef[] = [
  {
    id: 'explorer',
    name: 'Paquete de Explorador',
    items: [
      { name: 'Mochila', quantity: 1, weight: 5 },
      { name: 'Saco de dormir', quantity: 1, weight: 7 },
      { name: 'Antorchas', quantity: 10, weight: 1 },
      { name: 'Raciones (días)', quantity: 10, weight: 2 },
      { name: 'Odre de agua', quantity: 1, weight: 5 },
      { name: 'Cuerda de cáñamo (50 ft)', quantity: 1, weight: 10 },
    ],
  },
  {
    id: 'dungeoneer',
    name: 'Paquete de Mazmorras',
    items: [
      { name: 'Mochila', quantity: 1, weight: 5 },
      { name: 'Palanca de hierro', quantity: 1, weight: 5 },
      { name: 'Martillo y 10 pitones', quantity: 1, weight: 5 },
      { name: 'Antorchas', quantity: 10, weight: 1 },
      { name: 'Raciones (días)', quantity: 10, weight: 2 },
      { name: 'Cuerda de cáñamo (50 ft)', quantity: 1, weight: 10 },
    ],
  },
  {
    id: 'priest',
    name: 'Paquete de Sacerdote',
    items: [
      { name: 'Mochila y manta', quantity: 1, weight: 8 },
      { name: 'Velas', quantity: 10, weight: 0.1 },
      { name: 'Incienso y cepillo de limosnas', quantity: 1, weight: 2 },
      { name: 'Símbolo Sagrado', quantity: 1, weight: 1 },
      { name: 'Raciones (días)', quantity: 2, weight: 2 },
    ],
  },
  {
    id: 'scholar',
    name: 'Paquete de Erudito',
    items: [
      { name: 'Mochila', quantity: 1, weight: 5 },
      { name: 'Libro de conocimiento', quantity: 1, weight: 5 },
      { name: 'Tintero y pluma', quantity: 1, weight: 0.5 },
      { name: 'Hojas de pergamino', quantity: 10, weight: 0.1 },
      { name: 'Bolsa de arena y cuchillo', quantity: 1, weight: 1 },
    ],
  },
  {
    id: 'burglar',
    name: 'Paquete de Ladrón',
    items: [
      { name: 'Mochila', quantity: 1, weight: 5 },
      { name: 'Bolsa de 1000 rodamientos metálicos', quantity: 1, weight: 2 },
      { name: 'Herramientas de ladrón', quantity: 1, weight: 1 },
      { name: 'Palanca y 5 velas', quantity: 1, weight: 5 },
      { name: 'Linterna sorda y 2 frascos de aceite', quantity: 1, weight: 4 },
      { name: 'Cuerda de cáñamo (50 ft)', quantity: 1, weight: 10 },
    ],
  },
  {
    id: 'diplomat',
    name: 'Paquete de Diplomático',
    items: [
      { name: 'Cofre y 2 estuches de mapas/pergaminos', quantity: 1, weight: 27 },
      { name: 'Ropas finas', quantity: 1, weight: 6 },
      { name: 'Tinta, pluma y 5 papeles', quantity: 1, weight: 0.5 },
      { name: 'Frasco de perfume y cera de sellar', quantity: 1, weight: 1 },
    ],
  },
];

export const STARTER_SPELLS_5E: SpellEntry[] = [
  {
    id: 'sp-firebolt',
    name: 'Saeta de Fuego',
    level: 0,
    school: 'Evocación',
    concentration: false,
    damage_formula: '1d10',
    save_ability: 'ATAQUE',
    description: 'Rayo ígneo a distancia (120 ft).',
  },
  {
    id: 'sp-eldritch',
    name: 'Descarga Sobrenatural',
    level: 0,
    school: 'Evocación',
    concentration: false,
    damage_formula: '1d10',
    save_ability: 'ATAQUE',
    description: 'Haz de energía crepitante de fuerza (120 ft).',
  },
  {
    id: 'sp-sacred-flame',
    name: 'Llama Sagrada',
    level: 0,
    school: 'Evocación',
    concentration: false,
    damage_formula: '1d8',
    save_ability: 'DES',
    description: 'Resplandor radiante descendente (60 ft, Salvación DES).',
  },
  {
    id: 'sp-magic-missile',
    name: 'Proyectil Mágico',
    level: 1,
    school: 'Evocación',
    concentration: false,
    damage_formula: '3d4+3',
    save_ability: '',
    description: '3 dardos brillantes de impacto automático (120 ft).',
  },
  {
    id: 'sp-cure-wounds',
    name: 'Curar Heridas',
    level: 1,
    school: 'Evocación',
    concentration: false,
    damage_formula: '1d8+3',
    save_ability: '',
    description: 'Toque curativo que restaura puntos de golpe.',
  },
  {
    id: 'sp-burning-hands',
    name: 'Manos Ardientes',
    level: 1,
    school: 'Evocación',
    concentration: false,
    damage_formula: '3d6',
    save_ability: 'DES',
    description: 'Cono de 15 ft de llamas (Salvación DES mitad).',
  },
  {
    id: 'sp-bless',
    name: 'Bendición',
    level: 1,
    school: 'Encantamiento',
    concentration: true,
    damage_formula: '1d4',
    save_ability: '',
    description: 'Hasta 3 criaturas suman +1d4 a ataques y salvaciones (Concentración).',
  },
  {
    id: 'sp-hex',
    name: 'Maleficio (Hex)',
    level: 1,
    school: 'Encantamiento',
    concentration: true,
    damage_formula: '1d6',
    save_ability: '',
    description: '+1d6 necrótico al golpear al objetivo y desventaja en característica (Concentración).',
  },
  {
    id: 'sp-shield-faith',
    name: 'Escudo de Fe',
    level: 1,
    school: 'Abjuración',
    concentration: true,
    damage_formula: '',
    save_ability: '',
    description: '+2 a la CA de una criatura a 60 ft (Concentración).',
  },
  {
    id: 'sp-scorching-ray',
    name: 'Rayo Abrasador',
    level: 2,
    school: 'Evocación',
    concentration: false,
    damage_formula: '2d6',
    save_ability: 'ATAQUE',
    description: '3 rayos de fuego a 120 ft (2d6 cada uno).',
  },
  {
    id: 'sp-hold-person',
    name: 'Inmovilizar Persona',
    level: 2,
    school: 'Encantamiento',
    concentration: true,
    damage_formula: '',
    save_ability: 'SAB',
    description: 'Paraliza a un humanoide (Salvación SAB, Concentración).',
  },
  {
    id: 'sp-fireball',
    name: 'Bola de Fuego',
    level: 3,
    school: 'Evocación',
    concentration: false,
    damage_formula: '8d6',
    save_ability: 'DES',
    description: 'Esfera de 20 ft de radio a 150 ft (Salvación DES mitad).',
  },
  {
    id: 'sp-spirit-guardians',
    name: 'Guardianes Espirituales',
    level: 3,
    school: 'Conjuración',
    concentration: true,
    damage_formula: '3d8',
    save_ability: 'SAB',
    description: 'Aura de 15 ft alrededor tuyo que ralentiza y daña enemigos (Concentración).',
  },
  {
    id: 'sp-healing-word',
    name: 'Palabra de Curación',
    level: 1,
    school: 'Evocación',
    concentration: false,
    damage_formula: '1d4+3',
    save_ability: '',
    description: 'Acción adicional a 60 ft para curar a un aliado.',
  },
  {
    id: 'sp-divine-favor',
    name: 'Favor Divino',
    level: 1,
    school: 'Evocación',
    concentration: true,
    damage_formula: '1d4',
    save_ability: '',
    description: 'Acción adicional: tus ataques de arma infligen +1d4 radiante (Concentración).',
  },
  {
    id: 'sp-command',
    name: 'Orden Imperiosa',
    level: 1,
    school: 'Encantamiento',
    concentration: false,
    damage_formula: '',
    save_ability: 'SAB',
    description: 'Orden de una palabra a una criatura (Salvación SAB).',
  },
  {
    id: 'sp-misty-step',
    name: 'Paso Brumoso',
    level: 2,
    school: 'Conjuración',
    concentration: false,
    damage_formula: '',
    save_ability: '',
    description: 'Acción adicional: teletransporte hasta 30 ft a un espacio visible.',
  },
  {
    id: 'sp-magic-weapon',
    name: 'Arma Mágica',
    level: 2,
    school: 'Transmutación',
    concentration: true,
    damage_formula: '',
    save_ability: '',
    description: 'Acción adicional: convierte un arma en mágica +1 al ataque y daño (Concentración).',
  },
  {
    id: 'sp-counterspell',
    name: 'Contrahechizo',
    level: 3,
    school: 'Abjuración',
    concentration: false,
    damage_formula: '',
    save_ability: '',
    description: 'Reacción para interrumpir el lanzamiento de un conjuro enemigo.',
  },
  {
    id: 'sp-haste',
    name: 'Acelerar',
    level: 3,
    school: 'Transmutación',
    concentration: true,
    damage_formula: '',
    save_ability: '',
    description: 'Velocidad x2, +2 CA, ventaja en salvaciones DES y 1 acción extra (Concentración).',
  },
];

// --- Motor de Mecánicas Automáticas (Módulo 0) ---

export const SPELL_POINTS_BY_LEVEL: number[] = [
  0, 4, 6, 14, 17, 27, 32, 38, 44, 57, 64, 73, 73, 83, 83, 94, 94, 107, 114, 123, 133,
];

export const SPELL_POINT_COST: Record<number, number> = {
  0: 0,
  1: 2,
  2: 3,
  3: 5,
  4: 6,
  5: 7,
  6: 9,
  7: 10,
  8: 11,
  9: 13,
};

export function calcSpellPointsMax(
  level: number,
  casterType: 'full' | 'half' | 'third' | 'pact' | 'none'
): number {
  if (casterType === 'none' || casterType === 'pact') return 0;
  const effLevel =
    casterType === 'full'
      ? level
      : casterType === 'half'
        ? Math.floor(level / 2)
        : Math.floor(level / 3);
  const clamped = Math.max(0, Math.min(20, effLevel));
  return SPELL_POINTS_BY_LEVEL[clamped] ?? 0;
}

export function extraAttacksForClass(classNameOrId: string, level: number): number {
  const k = classNameOrId.toLowerCase();
  if (k.includes('fighter') || k.includes('guerrero')) {
    if (level >= 20) return 4;
    if (level >= 11) return 3;
    if (level >= 5) return 2;
    return 1;
  }
  if (
    k.includes('barbarian') ||
    k.includes('bárbaro') ||
    k.includes('paladin') ||
    k.includes('paladín') ||
    k.includes('ranger') ||
    k.includes('explorador') ||
    k.includes('monk') ||
    k.includes('monje')
  ) {
    return level >= 5 ? 2 : 1;
  }
  return 1;
}

export interface FeatDef {
  id: string;
  name: string;
  description: string;
  mechanics: {
    hp_per_level?: number;
    initiative_bonus?: number;
    speed_bonus?: number;
    concentration_advantage?: boolean;
    resource?: { name: string; max: number; reset_on: 'short' | 'long' };
  };
}

export interface SubclassDef {
  id: string;
  classId: string;
  name: string;
  description: string;
  mechanics: {
    resource?: { name: string; max: number; reset_on: 'short' | 'long' };
    heavy_armor?: boolean;
  };
}

function normalizeSpellName(name: string): string {
  return name
    .toLowerCase()
    .replace(/\([^)]*\)/g, '')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-z0-9]/g, '');
}

const STARTER_SPELL_NAMES = new Set(STARTER_SPELLS_5E.map((s) => normalizeSpellName(s.name)));

const SKILL_NAME_TO_ID: Record<string, string> = Object.fromEntries(
  SKILLS_5E.map((s) => [s.name.toLowerCase(), s.id])
);

export function parseCompendium(entries: CompendiumEntry[]) {
  const extraRaces: RaceDef[] = [];
  const extraBackgrounds: BackgroundDef[] = [];
  const subclasses: SubclassDef[] = [];
  const feats: FeatDef[] = [];
  const extraSpells: SpellEntry[] = [];
  const seenSpells = new Set<string>(STARTER_SPELL_NAMES);

  for (const e of entries) {
    let data: Record<string, unknown> = {};
    let mech: Record<string, unknown> = {};
    try {
      data = e.data_json ? JSON.parse(e.data_json) : {};
    } catch {
      data = {};
    }
    try {
      mech = e.mechanics_json ? JSON.parse(e.mechanics_json) : {};
    } catch {
      mech = {};
    }

    if (e.category === 'race') {
      extraRaces.push({
        id: e.id,
        name: e.name,
        bonuses: (data.bonuses as Partial<Record<AbilityKey, number>>) ?? {},
        speed: typeof data.speed === 'number' ? data.speed : 30,
        darkvisionFt:
          typeof mech.darkvision_ft === 'number'
            ? mech.darkvision_ft
            : typeof data.darkvision_ft === 'number'
              ? data.darkvision_ft
              : 0,
        traits: String(data.traits ?? data.description ?? ''),
      });
    } else if (e.category === 'background') {
      const rawSkills = Array.isArray(mech.skill_proficiencies)
        ? (mech.skill_proficiencies as string[])
        : Array.isArray(data.skills)
          ? (data.skills as string[]).map((s) => SKILL_NAME_TO_ID[s.toLowerCase()] ?? s.toLowerCase())
          : [];
      extraBackgrounds.push({
        id: e.id,
        name: e.name,
        skills: rawSkills.filter((sk) => SKILLS_5E.some((def) => def.id === sk)),
        gp: typeof data.gp === 'number' ? data.gp : 10,
        feature: String(data.description ?? ''),
      });
    } else if (e.category === 'subclass') {
      subclasses.push({
        id: e.id,
        classId: String(data.class_id ?? '').toLowerCase(),
        name: e.name,
        description: String(data.description ?? ''),
        mechanics: mech as SubclassDef['mechanics'],
      });
    } else if (e.category === 'feat') {
      feats.push({
        id: e.id,
        name: e.name,
        description: String(data.description ?? ''),
        mechanics: mech as FeatDef['mechanics'],
      });
    } else if (e.category === 'spell') {
      const norm = normalizeSpellName(e.name);
      if (seenSpells.has(norm)) continue;
      seenSpells.add(norm);
      extraSpells.push({
        id: e.id,
        name: e.name,
        level: typeof data.level === 'number' ? data.level : 1,
        school: String(data.school ?? 'Evocación'),
        concentration: Boolean(data.concentration ?? mech.concentration),
        damage_formula: String(data.damage_formula ?? ''),
        save_ability: String(data.save_ability ?? ''),
        description: String(data.description ?? ''),
      });
    }
  }

  return { extraRaces, extraBackgrounds, subclasses, feats, extraSpells };
}

export const XP_THRESHOLDS_5E: number[] = [
  0, 300, 900, 2700, 6500, 14000, 23000, 34000, 48000, 64000, 85000, 100000, 120000, 140000,
  165000, 195000, 225000, 265000, 305000, 355000,
];

export function nextLevelXp(level: number): number {
  const clamped = Math.max(1, Math.min(20, Math.floor(level)));
  if (clamped >= 20) return XP_THRESHOLDS_5E[19];
  return XP_THRESHOLDS_5E[clamped];
}
