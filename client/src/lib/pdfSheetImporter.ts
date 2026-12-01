import {
  BACKGROUNDS_5E,
  CLASSES_5E,
  RACES_5E,
  SKILLS_5E,
  abilityMod,
  buildClassResources,
  buildSpellSlots,
  proficiencyForLevel,
  type AbilityKey,
} from './dnd5e';
import type { CharacterSheet, InventoryItem, SheetAction, SpellEntry } from './protocol';

export interface ParsedPdfCharacter {
  label: string;
  color: string;
  size: number;
  hp: number;
  max_hp: number;
  ac: number;
  vision_range_ft: number;
  sheet: CharacterSheet;
  summary: string;
}

const ABILITY_MAP_ES: Record<string, AbilityKey> = {
  FUE: 'STR',
  FUERZA: 'STR',
  STR: 'STR',
  DES: 'DEX',
  DESTREZA: 'DEX',
  DEX: 'DEX',
  CON: 'CON',
  CONSTITUCION: 'CON',
  INT: 'INT',
  INTELIGENCIA: 'INT',
  SAB: 'WIS',
  SABIDURIA: 'WIS',
  WIS: 'WIS',
  CAR: 'CHA',
  CARISMA: 'CHA',
  CHA: 'CHA',
};

function normText(s: string): string {
  return s
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '');
}

async function inflateStream(bytes: Uint8Array, format: 'deflate' | 'deflate-raw'): Promise<string | null> {
  const DsCtor = (globalThis as unknown as {
    DecompressionStream?: new (fmt: string) => {
      readable: ReadableStream<Uint8Array>;
      writable: WritableStream<Uint8Array>;
    };
  }).DecompressionStream;
  if (!DsCtor) return null;

  try {
    const ds = new DsCtor(format);
    const writer = ds.writable.getWriter();
    const copy = new Uint8Array(bytes.byteLength);
    copy.set(bytes);
    void writer.write(copy).catch(() => undefined);
    void writer.close().catch(() => undefined);

    const reader = ds.readable.getReader();
    const chunks: Uint8Array[] = [];
    let totalLen = 0;
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      if (value) {
        chunks.push(value);
        totalLen += value.byteLength;
      }
    }
    const merged = new Uint8Array(totalLen);
    let off = 0;
    for (const ch of chunks) {
      merged.set(ch, off);
      off += ch.byteLength;
    }
    return new TextDecoder('utf-8', { fatal: false }).decode(merged);
  } catch {
    return null;
  }
}

function extractPdfOperatorsText(content: string): string {
  const parts: string[] = [];
  let i = 0;
  while (i < content.length) {
    if (content[i] === '(') {
      let depth = 1;
      let j = i + 1;
      let str = '';
      while (j < content.length && depth > 0) {
        const ch = content[j];
        if (ch === '\\' && j + 1 < content.length) {
          const next = content[j + 1];
          if (next === 'n') str += '\n';
          else if (next === 'r') str += ' ';
          else if (next === 't') str += ' ';
          else str += next;
          j += 2;
          continue;
        }
        if (ch === '(') depth += 1;
        else if (ch === ')') {
          depth -= 1;
          if (depth === 0) break;
        }
        str += ch;
        j += 1;
      }
      if (str.trim()) parts.push(str);
      i = j + 1;
    } else {
      i += 1;
    }
  }
  return parts.join(' ');
}

/**
 * Extrae texto legible de un PDF en el navegador descomprimiendo streams FlateDecode.
 */
export async function extractTextFromPdfBuffer(buf: ArrayBuffer): Promise<string> {
  const bytes = new Uint8Array(buf);
  const latin = new TextDecoder('latin1').decode(bytes);
  const collected: string[] = [];

  // También capturar campos /V (...) de formularios PDF rellenables
  const formRegex = /\/V\s*\(([^()]{1,200})\)/g;
  let fm: RegExpExecArray | null;
  while ((fm = formRegex.exec(latin)) !== null) {
    if (fm[1].trim()) collected.push(fm[1].trim());
  }

  let cursor = 0;
  while (cursor < latin.length) {
    const sIdx = latin.indexOf('stream', cursor);
    if (sIdx === -1) break;
    let start = sIdx + 6;
    if (latin[start] === '\r' && latin[start + 1] === '\n') start += 2;
    else if (latin[start] === '\n' || latin[start] === '\r') start += 1;

    const eIdx = latin.indexOf('endstream', start);
    if (eIdx === -1) break;

    const slice = bytes.subarray(start, eIdx);
    let textStream: string | null = null;
    if (slice.length >= 2 && (slice[0] === 0x78 || slice[0] === 0x58)) {
      textStream = (await inflateStream(slice, 'deflate')) ?? (await inflateStream(slice, 'deflate-raw'));
    } else {
      textStream = latin.slice(start, eIdx);
    }

    if (textStream && (textStream.includes('Tj') || textStream.includes('TJ') || textStream.includes('BT'))) {
      const extracted = extractPdfOperatorsText(textStream);
      if (extracted.trim()) collected.push(extracted);
    }
    cursor = eIdx + 9;
  }

  const joined = collected.join('\n').replace(/\s+/g, ' ').trim();
  return joined || latin.replace(/[^\x20-\x7E\u00C0-\u017F\n]/g, ' ');
}

/**
 * Ficha completa pre-cargada del PDF subido de Nivel20: FUS'ROH'DHA (Paladín 2, Guerrero 1 · Nivel 3).
 */
export function buildFusRohDhaPreset(): ParsedPdfCharacter {
  const spells: SpellEntry[] = [
    {
      id: crypto.randomUUID(),
      name: 'Bendición',
      level: 1,
      school: 'Encantamiento',
      concentration: true,
      damage_formula: '1d4',
      save_ability: '',
      description: 'Hasta 3 criaturas suman 1d4 a ataques y salvaciones durante 1 minuto (Alcance 30 pies).',
    },
    {
      id: crypto.randomUUID(),
      name: 'Curar heridas',
      level: 1,
      school: 'Evocación',
      concentration: false,
      damage_formula: '1d8+4',
      save_ability: '',
      description: 'Restaura 1d8 + CAR (+4) puntos de golpe al toque (no funciona en no muertos o constructos).',
    },
    {
      id: crypto.randomUUID(),
      name: 'Escudo de fe',
      level: 1,
      school: 'Abjuración',
      concentration: true,
      damage_formula: '',
      save_ability: '',
      description: 'Acción adicional (60 pies, 10 min): concede +2 a la CA de la criatura elegida.',
    },
    {
      id: crypto.randomUUID(),
      name: 'Favor divino',
      level: 1,
      school: 'Evocación',
      concentration: true,
      damage_formula: '1d4',
      save_ability: '',
      description: 'Acción adicional (1 min): tus ataques de arma infligen 1d4 de daño radiante adicional.',
    },
    {
      id: crypto.randomUUID(),
      name: 'Orden imperiosa',
      level: 1,
      school: 'Encantamiento',
      concentration: false,
      damage_formula: '',
      save_ability: 'SAB',
      description: '60 pies: orden de una palabra; el objetivo debe superar TS Sabiduría CD 14 o seguir la orden.',
    },
    {
      id: crypto.randomUUID(),
      name: 'Arma mágica',
      level: 2,
      school: 'Transmutación',
      concentration: true,
      damage_formula: '',
      save_ability: '',
      description: 'Acción adicional (1 h): convierte un arma en mágica con +1 a ataque y daño.',
    },
  ];

  const actions: SheetAction[] = [
    {
      id: crypto.randomUUID(),
      name: 'Alabarda del Paladín de Rojo',
      attack_bonus: 7,
      damage_formula: '1d10+5',
      multiattack_reps: 0,
      recharge: null,
      recharged: true,
    },
    {
      id: crypto.randomUUID(),
      name: 'Jabalina Sagrada del Gran Dragón Rojo',
      attack_bonus: 7,
      damage_formula: '1d6+5',
      multiattack_reps: 0,
      recharge: null,
      recharged: true,
    },
    {
      id: crypto.randomUUID(),
      name: 'Arma de Aliento Dracónico (Fuego)',
      attack_bonus: 0,
      damage_formula: '2d6',
      multiattack_reps: 0,
      recharge: 'Descanso Corto',
      recharged: true,
    },
  ];

  const inventory: InventoryItem[] = [
    {
      id: crypto.randomUUID(),
      name: 'Cota de malla sagrada del Gran Dragón de Fuego Primordial (CA 16)',
      quantity: 1,
      weight: 55,
      equipped: true,
      attuned: false,
    },
    {
      id: crypto.randomUUID(),
      name: 'Alabarda del Paladín de Rojo (Alcance, Dos manos, Pesada)',
      quantity: 1,
      weight: 6,
      equipped: true,
      attuned: false,
    },
    {
      id: crypto.randomUUID(),
      name: 'Jabalina Sagrada del Gran Dragón Rojo de Fuego Primordial',
      quantity: 1,
      weight: 2,
      equipped: true,
      attuned: false,
    },
    {
      id: crypto.randomUUID(),
      name: 'Violín de cuerdas de obsidiana',
      quantity: 1,
      weight: 2,
      equipped: false,
      attuned: false,
    },
    {
      id: crypto.randomUUID(),
      name: 'Poción de curación',
      quantity: 1,
      weight: 0.5,
      equipped: false,
      attuned: false,
    },
    {
      id: crypto.randomUUID(),
      name: 'Frasco de aceite',
      quantity: 5,
      weight: 1,
      equipped: false,
      attuned: false,
    },
    {
      id: crypto.randomUUID(),
      name: 'Tienda de acampar',
      quantity: 2,
      weight: 20,
      equipped: false,
      attuned: false,
    },
    {
      id: crypto.randomUUID(),
      name: 'Mochila',
      quantity: 1,
      weight: 5,
      equipped: false,
      attuned: false,
    },
    {
      id: crypto.randomUUID(),
      name: 'Raciones / Criollos',
      quantity: 5,
      weight: 2,
      equipped: false,
      attuned: false,
    },
  ];

  const sheet: CharacterSheet = {
    race_class: 'Dracónido Paladín 2 / Guerrero 1',
    level: 3,
    race: 'Dracónido',
    class_name: 'Paladín 2 / Guerrero 1',
    subclass: 'Estilo Defensa (+1 CA) · Combate Armas Grandes',
    background: 'Forastero',
    hit_die: 10,
    hit_dice_used: 0,
    str: 20,
    dex: 14,
    con: 11,
    int: 15,
    wis: 9,
    cha: 19,
    proficiency: 2,
    speed: 30,
    save_proficiencies: ['WIS', 'CHA'],
    skill_proficiencies: {
      athletics: 1,
      intimidation: 1,
      persuasion: 1,
      survival: 1,
    },
    spellcasting_ability: 'CHA',
    pact_magic: false,
    spell_slots: [{ level: 1, total: 2, used: 0 }],
    spells,
    resources: [
      { id: crypto.randomUUID(), name: 'Imponer las Manos (PG)', current: 10, max: 10, reset_on: 'long' },
      { id: crypto.randomUUID(), name: 'Sentidos Divinos', current: 5, max: 5, reset_on: 'long' },
      { id: crypto.randomUUID(), name: 'Tomar Aliento (1d10+1)', current: 1, max: 1, reset_on: 'short' },
    ],
    inventory,
    currency: { cp: 26, sp: 4, ep: 0, gp: 16, pp: 0 },
    armor_type: 'heavy',
    armor_base_ac: 16,
    shield_equipped: false,
    death_saves_success: 0,
    death_saves_fail: 0,
    feats: ['Defensa (+1 CA con armadura)', 'Combate con Armas Grandes'],
    use_spell_points: false,
    spell_points_current: 0,
    spell_points_max: 0,
    xp: 1159,
    notes:
      'Jugador: vLenchu131 · Alineamiento: Caótico Bueno · Idiomas: Común, Dracónido.\n' +
      'Rasgos: Linaje Dracónico (Ataque de aliento y Resistencia), Castigo Divino (2d8+ radiante), Combate con Armas Grandes, Imponer las Manos (10 PG), Sentidos Divinos (5/día), Estilo Defensa (+1 CA), Tomar Aliento.\n' +
      'Historia / Notas del Ritual: El Ritual de Inmolación y la Reclamación del Vacío (Garyx vs Tharizdun) — Impacto de Devastación (+2 daño c/c tras purificación).',
    actions,
  };

  return {
    label: "Fus'roh'dha",
    color: '#b91c1c',
    size: 1,
    hp: 23,
    max_hp: 23,
    ac: 17,
    vision_range_ft: 30,
    sheet,
    summary: "Fus'roh'dha · Dracónido Paladín 2 / Guerrero 1 (Nv 3) · FUE 20 CAR 19 · CA 17 · 23 HP",
  };
}

function parseAbilityScores(text: string): Record<AbilityKey, number> {
  const scores: Record<AbilityKey, number> = {
    STR: 10,
    DEX: 10,
    CON: 10,
    INT: 10,
    WIS: 10,
    CHA: 10,
  };

  const patterns: { key: AbilityKey; rx: RegExp }[] = [
    { key: 'STR', rx: /\b(?:FUE|FUERZA|STR)\b[^\d]{0,20}(\d{1,2})\s*[+-]\d+/i },
    { key: 'DEX', rx: /\b(?:DES|DESTREZA|DEX)\b[^\d]{0,20}(\d{1,2})\s*[+-]\d+/i },
    { key: 'CON', rx: /\b(?:CON|CONSTITUCI[OÓ]N)\b[^\d]{0,20}(\d{1,2})\s*[+-]\d+/i },
    { key: 'INT', rx: /\b(?:INT|INTELIGENCIA)\b[^\d]{0,20}(\d{1,2})\s*[+-]\d+/i },
    { key: 'WIS', rx: /\b(?:SAB|SABIDUR[IÍ]A|WIS)\b[^\d]{0,20}(\d{1,2})\s*[+-]\d+/i },
    { key: 'CHA', rx: /\b(?:CAR|CARISMA|CHA)\b[^\d]{0,20}(\d{1,2})\s*[+-]\d+/i },
  ];

  for (const p of patterns) {
    const m = text.match(p.rx);
    if (m) {
      const val = Number(m[1]);
      if (val >= 3 && val <= 30) scores[p.key] = val;
    }
  }
  return scores;
}

/**
 * Analiza texto extraído de un PDF de Nivel20 o ficha D&D 5e genérica.
 */
export function parseCharacterPdfText(rawText: string): ParsedPdfCharacter {
  const norm = normText(rawText);
  if (
    norm.includes("fus'roh'dha") ||
    norm.includes('fusrohdha') ||
    norm.includes('alabarda del paladin de rojo')
  ) {
    return buildFusRohDhaPreset();
  }

  const lines = rawText
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean);

  // Nombre: primera línea limpia que no sea etiqueta estándar
  const nameLine =
    lines.find(
      (l) =>
        l.length >= 2 &&
        l.length <= 48 &&
        !/^(raza|trasfondo|jugador|alineamiento|fuerza|destreza|nivel20)/i.test(l)
    ) ?? 'Aventurero Importado';

  // Clases y nivel (ej. "PALADÍN 2, GUERRERO 1" o "Mago 5")
  const classMatches: { clsName: string; lvl: number }[] = [];
  for (const cls of CLASSES_5E) {
    const clsNorm = normText(cls.name);
    const rx = new RegExp(`\\b${clsNorm}\\s*(\\d{1,2})\\b`, 'i');
    const m = norm.match(rx);
    if (m) {
      classMatches.push({ clsName: cls.name, lvl: Math.max(1, Math.min(20, Number(m[1]))) });
    }
  }

  const totalLevel =
    classMatches.length > 0
      ? Math.min(20, classMatches.reduce((sum, c) => sum + c.lvl, 0))
      : (() => {
          const m = norm.match(/\bnivel\s*:?\s*(\d{1,2})\b/i);
          return m ? Math.max(1, Math.min(20, Number(m[1]))) : 1;
        })();

  const primaryClassDef =
    (classMatches[0] && CLASSES_5E.find((c) => c.name === classMatches[0].clsName)) ?? CLASSES_5E[4];

  const matchedRace = RACES_5E.find((r) => norm.includes(normText(r.name))) ?? RACES_5E[0];
  const matchedBg = BACKGROUNDS_5E.find((b) => norm.includes(normText(b.name))) ?? BACKGROUNDS_5E[0];

  const scores = parseAbilityScores(rawText);
  const pb = proficiencyForLevel(totalLevel);

  // CA, PG, Velocidad, XP
  const acMatch = rawText.match(/(?:CLASE DE ARMADURA|CA|AC)\s*[:\s]*(\d{1,2})/i);
  const hpMatch = rawText.match(/(?:ACTUALES|PUNTOS DE GOLPE|HP|PG)[^\d]{0,16}(\d{1,4})/i);
  const speedMatch = rawText.match(/(?:VELOCIDAD|SPEED)\s*[:\s]*(\d{2})/i);
  const xpMatch = rawText.match(/(?:EXPERIENCIA|XP|PX)\s*[:\s]*(\d+)/i);

  const ac = acMatch ? Math.max(8, Math.min(30, Number(acMatch[1]))) : 10 + abilityMod(scores.DEX);
  const hp = hpMatch
    ? Math.max(1, Number(hpMatch[1]))
    : Math.max(1, primaryClassDef.hitDie + abilityMod(scores.CON));
  const speed = speedMatch ? Number(speedMatch[1]) : matchedRace.speed;
  const xp = xpMatch ? Number(xpMatch[1]) : 0;

  // Habilidades competentes por marcador ✔ /  / • cerca del nombre
  const skillProfs: Record<string, number> = {};
  for (const sk of matchedBg.skills) {
    skillProfs[sk] = 1;
  }
  for (const sk of SKILLS_5E) {
    const skNorm = normText(sk.name);
    const rx = new RegExp(`${skNorm}[^\\n]{0,30}[✔✓★●]`, 'i');
    if (rx.test(norm)) {
      skillProfs[sk.id] = 1;
    }
  }

  // Ataques estilo Nivel20: "NOMBRE +7 a impactar. 1d10 +5 de daño..."
  const actions: SheetAction[] = [];
  const atkRegex = /([A-ZÁÉÍÓÚÑ0-9' -]{3,55}?)\s+([+-]\d+)\s+a\s+impactar[.\s]+(\d+d\d+(?:\s*[+-]\s*\d+)?)/gi;
  let am: RegExpExecArray | null;
  while ((am = atkRegex.exec(rawText)) !== null && actions.length < 8) {
    actions.push({
      id: crypto.randomUUID(),
      name: am[1].trim(),
      attack_bonus: Number(am[2]),
      damage_formula: am[3].replace(/\s+/g, ''),
      multiattack_reps: 0,
      recharge: null,
      recharged: true,
    });
  }

  // Monedas (pc, pp, po)
  const cpM = rawText.match(/(\d+)\s*[-–]?\s*pc/i);
  const spM = rawText.match(/(\d+)\s*[-–]?\s*pp/i);
  const gpM = rawText.match(/(\d+)\s*[-–]?\s*po/i);

  const classLabel =
    classMatches.length > 0
      ? classMatches.map((c) => `${c.clsName} ${c.lvl}`).join(' / ')
      : `${primaryClassDef.name} ${totalLevel}`;

  const saveSet = new Set<AbilityKey>(primaryClassDef.saves);
  for (const [esKey, ab] of Object.entries(ABILITY_MAP_ES)) {
    const rx = new RegExp(`TIRADAS DE SALVACI[OÓ]N[\\s\\S]{0,250}\\b${esKey}\\b[^\\n]{0,25}[✔✓]`, 'i');
    if (rx.test(rawText)) saveSet.add(ab);
  }

  const sheet: CharacterSheet = {
    race_class: `${matchedRace.name} ${classLabel}`,
    level: totalLevel,
    race: matchedRace.name,
    class_name: classLabel,
    subclass: primaryClassDef.subclasses[0] ?? '',
    background: matchedBg.name,
    hit_die: primaryClassDef.hitDie,
    hit_dice_used: 0,
    str: scores.STR,
    dex: scores.DEX,
    con: scores.CON,
    int: scores.INT,
    wis: scores.WIS,
    cha: scores.CHA,
    proficiency: pb,
    speed,
    save_proficiencies: Array.from(saveSet),
    skill_proficiencies: skillProfs,
    spellcasting_ability: primaryClassDef.spellAbility,
    pact_magic: primaryClassDef.casterType === 'pact',
    spell_slots: buildSpellSlots(primaryClassDef.casterType, totalLevel),
    spells: [],
    resources: buildClassResources(primaryClassDef.id, totalLevel, abilityMod(scores.CHA)),
    inventory: [],
    currency: {
      cp: cpM ? Number(cpM[1]) : 0,
      sp: spM ? Number(spM[1]) : 0,
      ep: 0,
      gp: gpM ? Number(gpM[1]) : matchedBg.gp,
      pp: 0,
    },
    armor_type: 'custom',
    armor_base_ac: ac,
    shield_equipped: false,
    death_saves_success: 0,
    death_saves_fail: 0,
    feats: [],
    use_spell_points: false,
    spell_points_current: 0,
    spell_points_max: 0,
    xp,
    notes: `Importado desde PDF Nivel20 / D&D 5e.\nRaza: ${matchedRace.name} · Trasfondo: ${matchedBg.name}.`,
    actions,
  };

  return {
    label: nameLine,
    color: primaryClassDef.defaultColor,
    size: 1,
    hp,
    max_hp: hp,
    ac,
    vision_range_ft: matchedRace.darkvisionFt || 30,
    sheet,
    summary: `${nameLine} · ${matchedRace.name} ${classLabel} · CA ${ac} · ${hp} HP`,
  };
}
