<script lang="ts">
  import {
    ARMORS_5E,
    BACKGROUNDS_5E,
    CLASSES_5E,
    GEAR_PACKS_5E,
    RACES_5E,
    SKILLS_5E,
    STARTER_SPELLS_5E,
    WEAPONS_5E,
    abilityMod,
    buildClassResources,
    buildSpellSlots,
    calcSpellPointsMax,
    computeArmorClass,
    extraAttacksForClass,
    parseCompendium,
    proficiencyForLevel,
    type AbilityKey,
    type CasterType,
  } from '../lib/dnd5e';
  import {
    buildFusRohDhaPreset,
    extractTextFromPdfBuffer,
    parseCharacterPdfText,
    type ParsedPdfCharacter,
  } from '../lib/pdfSheetImporter';
  import {
    LAYER_MENU_ORDER,
    type CharacterSheet,
    type CompendiumEntry,
    type InventoryItem,
    type SheetAction,
    type TokenLayer,
  } from '../lib/protocol';
  import { sanitizeMediaUrl } from '../lib/security';

  interface Props {
    isGm: boolean;
    gridSize: number;
    compendium?: CompendiumEntry[];
    onClose: () => void;
    onCreateCharacter: (payload: {
      label: string;
      color: string;
      size: number;
      layer: TokenLayer;
      hp: number;
      max_hp: number;
      ac: number;
      vision_range: number;
      avatar: string | null;
      sheet: CharacterSheet;
    }) => void;
  }

  let { isGm, gridSize, compendium = [], onClose, onCreateCharacter }: Props = $props();

  const STEPS = [
    '1. Origen',
    '2. Clase',
    '3. Atributos',
    '4. Habilidades',
    '5. Equipo',
    '6. Grimorio y Avatar',
  ];

  const ABILITIES: { k: AbilityKey; label: string; short: string }[] = [
    { k: 'STR', label: 'Fuerza', short: 'FUE' },
    { k: 'DEX', label: 'Destreza', short: 'DES' },
    { k: 'CON', label: 'Constitución', short: 'CON' },
    { k: 'INT', label: 'Inteligencia', short: 'INT' },
    { k: 'WIS', label: 'Sabiduría', short: 'SAB' },
    { k: 'CHA', label: 'Carisma', short: 'CAR' },
  ];

  const STANDARD_ARRAY = [15, 14, 13, 12, 10, 8];

  const POINT_BUY_COST: Record<number, number> = {
    8: 0,
    9: 1,
    10: 2,
    11: 3,
    12: 4,
    13: 5,
    14: 7,
    15: 9,
  };

  let step = $state(0);
  let systemMode = $state<'dnd5e' | 'universal'>('dnd5e');

  // Modo Universal / Genérico
  let uniSubtitle = $state('Personaje · Sistema Libre');
  let uniHp = $state(20);
  let uniAc = $state(12);
  let uniSpeed = $state(30);
  let uniVisionFt = $state(60);
  let uniNotes = $state('');
  let uniActions = $state<{ id: string; name: string; bonus: number; formula: string }[]>([
    { id: 'u1', name: 'Prueba de habilidad', bonus: 2, formula: '1d6' },
  ]);
  let uniNewActName = $state('');
  let uniNewActBonus = $state(0);
  let uniNewActFormula = $state('1d10');
  let lastExtractedPdfText = $state('');

  // Importador PDF Nivel20 / 5e
  let pdfFileEl = $state<HTMLInputElement | null>(null);
  let showPdfPaste = $state(false);
  let pdfPasteText = $state('');
  let pdfStatusMsg = $state<string | null>(null);
  let importedPdf = $state<ParsedPdfCharacter | null>(null);

  // Paso 1: Origen
  let charName = $state('Thalion');
  let raceId = $state('high_elf');
  let bgId = $state('sage');
  let useTashaOrigin = $state(false);
  let tashaPlus2 = $state<AbilityKey>('DEX');
  let tashaPlus1 = $state<AbilityKey>('INT');
  let freeRacePickA = $state<AbilityKey>('DEX');
  let freeRacePickB = $state<AbilityKey>('CON');

  // Paso 2: Clase y Multiclase opcional
  let classId = $state('wizard');
  let subclass = $state('Escuela de Evocación');
  let level = $state(1);
  let enableMulticlass = $state(false);
  let secondaryClassId = $state('fighter');
  let secondaryLevel = $state(1);

  // Paso 3: Atributos base (antes de bonos raciales)
  let attrMethod = $state<'standard' | 'pointbuy' | 'rolled' | 'manual'>('standard');
  let baseStats = $state<Record<AbilityKey, number>>({
    STR: 8,
    DEX: 14,
    CON: 13,
    INT: 15,
    WIS: 12,
    CHA: 10,
  });
  let rolledPool = $state<number[]>([15, 14, 13, 12, 10, 8]);
  let rolledAssign = $state<Record<AbilityKey, number>>({
    STR: 5,
    DEX: 1,
    CON: 2,
    INT: 0,
    WIS: 3,
    CHA: 4,
  });

  // Paso 4: Habilidades validadas
  let freeSkillMode = $state(false);
  let classSelectedSkills = $state<string[]>(['arcana', 'investigation']);
  let racialFreeSelectedSkills = $state<string[]>([]);
  let expertiseSkills = $state<string[]>([]);
  let manualSkills = $state<Record<string, number>>({});

  // Paso 5: Equipo
  let selectedArmorId = $state('none');
  let useShield = $state(false);
  let selectedWeaponIds = $state<string[]>(['quarterstaff', 'dagger']);
  let selectedPackId = $state('scholar');

  // Paso 6: Grimorio y Token
  let spellSearch = $state('');
  let spellLevelFilter = $state<'all' | '0' | '1' | '2' | '3+'>('all');
  let selectedSpellIds = $state<string[]>([
    'sp-firebolt',
    'sp-magic-missile',
    'sp-burning-hands',
  ]);
  let selectedFeatNames = $state<string[]>([]);
  let useSpellPoints = $state(false);
  let tokenColor = $state('#3b82f6');
  let tokenSize = $state(1);
  let tokenLayer = $state<TokenLayer>('tokens');
  let avatar = $state<string | null>(null);
  let avatarFileEl = $state<HTMLInputElement | null>(null);

  const compParsed = $derived(parseCompendium(compendium));
  const allRaces = $derived([...RACES_5E, ...compParsed.extraRaces]);
  const allBackgrounds = $derived([...BACKGROUNDS_5E, ...compParsed.extraBackgrounds]);
  const allSpells = $derived([...STARTER_SPELLS_5E, ...compParsed.extraSpells]);

  const selectedRace = $derived(allRaces.find((r) => r.id === raceId) ?? allRaces[0]);
  const selectedBg = $derived(allBackgrounds.find((b) => b.id === bgId) ?? allBackgrounds[0]);
  const selectedClass = $derived(CLASSES_5E.find((c) => c.id === classId) ?? CLASSES_5E[0]);
  const secondaryClass = $derived(
    CLASSES_5E.find((c) => c.id === secondaryClassId) ?? CLASSES_5E[4]
  );
  const selectedArmor = $derived(ARMORS_5E.find((a) => a.id === selectedArmorId) ?? ARMORS_5E[0]);
  const selectedPack = $derived(GEAR_PACKS_5E.find((p) => p.id === selectedPackId) ?? GEAR_PACKS_5E[0]);

  const classSubclasses = $derived.by(() => {
    const fromComp = compParsed.subclasses
      .filter((s) => !s.classId || s.classId === classId)
      .map((s) => s.name);
    return Array.from(new Set([...selectedClass.subclasses, ...fromComp]));
  });

  const totalLevel = $derived(
    Math.max(1, Math.min(20, level + (enableMulticlass ? Math.max(1, secondaryLevel) : 0)))
  );
  const pb = $derived(proficiencyForLevel(totalLevel));

  const effectiveBaseStats = $derived.by<Record<AbilityKey, number>>(() => {
    if (attrMethod === 'rolled') {
      return {
        STR: rolledPool[rolledAssign.STR] ?? 10,
        DEX: rolledPool[rolledAssign.DEX] ?? 10,
        CON: rolledPool[rolledAssign.CON] ?? 10,
        INT: rolledPool[rolledAssign.INT] ?? 10,
        WIS: rolledPool[rolledAssign.WIS] ?? 10,
        CHA: rolledPool[rolledAssign.CHA] ?? 10,
      };
    }
    return baseStats;
  });

  const racialBonuses = $derived.by<Record<AbilityKey, number>>(() => {
    const out: Record<AbilityKey, number> = { STR: 0, DEX: 0, CON: 0, INT: 0, WIS: 0, CHA: 0 };
    if (useTashaOrigin) {
      out[tashaPlus2] += 2;
      if (tashaPlus1 !== tashaPlus2) out[tashaPlus1] += 1;
      return out;
    }
    for (const ab of ABILITIES) {
      out[ab.k] = selectedRace.bonuses[ab.k] ?? 0;
    }
    const freeCount = selectedRace.freeAbilityChoices ?? 0;
    if (freeCount >= 1) out[freeRacePickA] += 1;
    if (freeCount >= 2 && freeRacePickB !== freeRacePickA) out[freeRacePickB] += 1;
    return out;
  });

  const finalStats = $derived<Record<AbilityKey, number>>({
    STR: effectiveBaseStats.STR + racialBonuses.STR,
    DEX: effectiveBaseStats.DEX + racialBonuses.DEX,
    CON: effectiveBaseStats.CON + racialBonuses.CON,
    INT: effectiveBaseStats.INT + racialBonuses.INT,
    WIS: effectiveBaseStats.WIS + racialBonuses.WIS,
    CHA: effectiveBaseStats.CHA + racialBonuses.CHA,
  });

  const pointBuySpent = $derived(
    ABILITIES.reduce(
      (sum, item) => sum + (POINT_BUY_COST[Math.max(8, Math.min(15, baseStats[item.k]))] ?? 0),
      0
    )
  );

  const effectiveCasterType = $derived.by<CasterType>(() => {
    if (selectedClass.casterType !== 'none') return selectedClass.casterType;
    if (enableMulticlass && secondaryClass.casterType !== 'none') return secondaryClass.casterType;
    if (
      (classId === 'fighter' && subclass === 'Caballero Arcano' && level >= 3) ||
      (classId === 'rogue' && subclass === 'Bribón Arcano' && level >= 3)
    ) {
      return 'half';
    }
    return 'none';
  });

  const effectiveSpellAbility = $derived.by<'' | AbilityKey>(() => {
    if (selectedClass.spellAbility) return selectedClass.spellAbility;
    if (enableMulticlass && secondaryClass.spellAbility) return secondaryClass.spellAbility;
    if (subclass === 'Caballero Arcano' || subclass === 'Bribón Arcano') return 'INT';
    return '';
  });

  const computedMaxHp = $derived.by(() => {
    const conMod = abilityMod(finalStats.CON);
    const lvl1 = selectedClass.hitDie + conMod;
    const perPrimary = Math.floor(selectedClass.hitDie / 2) + 1 + conMod;
    const primaryHp = lvl1 + Math.max(0, level - 1) * Math.max(1, perPrimary);
    const perSecondary = Math.floor(secondaryClass.hitDie / 2) + 1 + conMod;
    const secondaryHp = enableMulticlass
      ? Math.max(1, secondaryLevel) * Math.max(1, perSecondary)
      : 0;
    const featHpBonus = compParsed.feats
      .filter((f) => selectedFeatNames.includes(f.name))
      .reduce((acc, f) => acc + (f.mechanics.hp_per_level ?? 0) * totalLevel, 0);
    const hillDwarfBonus = raceId === 'hill_dwarf' ? totalLevel : 0;
    return Math.max(1, primaryHp + secondaryHp + featHpBonus + hillDwarfBonus);
  });

  const computedAc = $derived.by(() => {
    if (raceId === 'tortle' && selectedArmor.armorType === 'none') {
      return 17 + (useShield ? 2 : 0);
    }
    return computeArmorClass(
      selectedArmor.armorType,
      selectedArmor.baseAc,
      useShield,
      finalStats.DEX,
      finalStats.CON,
      finalStats.WIS
    );
  });

  // Habilidades calculadas con validación estricta
  const fixedSkillsSet = $derived(
    new Set([...selectedBg.skills, ...(selectedRace.racialSkills ?? [])])
  );
  const maxExpertise = $derived(
    classId === 'rogue' ? 2 : classId === 'bard' && level >= 3 ? (level >= 10 ? 4 : 2) : 0
  );

  const mergedSkills = $derived.by<Record<string, number>>(() => {
    if (freeSkillMode) {
      const map: Record<string, number> = { ...manualSkills };
      for (const sk of fixedSkillsSet) {
        if (!map[sk]) map[sk] = 1;
      }
      return map;
    }
    const map: Record<string, number> = {};
    for (const sk of fixedSkillsSet) map[sk] = 1;
    for (const sk of classSelectedSkills) map[sk] = 1;
    for (const sk of racialFreeSelectedSkills) map[sk] = 1;
    for (const sk of expertiseSkills) {
      if (map[sk]) map[sk] = 2;
    }
    return map;
  });

  const passivePerception = $derived(
    10 + abilityMod(finalStats.WIS) + (mergedSkills['perception'] ?? 0) * pb
  );

  const filteredSpells = $derived(
    allSpells.filter((sp) => {
      if (spellLevelFilter === '0' && sp.level !== 0) return false;
      if (spellLevelFilter === '1' && sp.level !== 1) return false;
      if (spellLevelFilter === '2' && sp.level !== 2) return false;
      if (spellLevelFilter === '3+' && sp.level < 3) return false;
      const q = spellSearch.trim().toLowerCase();
      if (q && !sp.name.toLowerCase().includes(q) && !sp.school.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    })
  );

  function handleRaceChange(nextRaceId: string) {
    raceId = nextRaceId;
    const r = allRaces.find((x) => x.id === nextRaceId);
    racialFreeSelectedSkills = [];
    if (r?.id === 'half_elf') {
      freeRacePickA = 'DEX';
      freeRacePickB = 'CON';
    } else if (r?.id === 'variant_human') {
      freeRacePickA = 'STR';
      freeRacePickB = 'CON';
    }
  }

  function handleClassChange(nextClassId: string) {
    classId = nextClassId;
    const cls = CLASSES_5E.find((c) => c.id === nextClassId);
    if (cls) {
      subclass = cls.subclasses[0] ?? '';
      tokenColor = cls.defaultColor;
      // Limpiar habilidades de clase previas y preseleccionar válidas
      const validDefaults = cls.allowedSkills
        .filter((sk) => !fixedSkillsSet.has(sk))
        .slice(0, cls.skillCount);
      classSelectedSkills = validDefaults;
      expertiseSkills = [];

      if (nextClassId === 'barbarian') selectedArmorId = 'barbarian';
      else if (nextClassId === 'monk') selectedArmorId = 'monk';
      else if (nextClassId === 'fighter' || nextClassId === 'paladin')
        selectedArmorId = 'chain_mail';
      else if (nextClassId === 'cleric' || nextClassId === 'ranger' || nextClassId === 'artificer')
        selectedArmorId = 'scale';
      else if (nextClassId === 'rogue' || nextClassId === 'bard' || nextClassId === 'warlock')
        selectedArmorId = 'leather';
      else selectedArmorId = 'none';
    }
  }

  function applyStandardArray() {
    attrMethod = 'standard';
    baseStats = { STR: 15, DEX: 14, CON: 13, INT: 12, WIS: 10, CHA: 8 };
  }

  function swapStandardValue(targetKey: AbilityKey, nextVal: number) {
    const oldVal = baseStats[targetKey];
    const otherKey = ABILITIES.find((a) => a.k !== targetKey && baseStats[a.k] === nextVal)?.k;
    const copy = { ...baseStats, [targetKey]: nextVal };
    if (otherKey) copy[otherKey] = oldVal;
    baseStats = copy;
  }

  function applyPointBuy() {
    attrMethod = 'pointbuy';
    baseStats = { STR: 10, DEX: 10, CON: 10, INT: 10, WIS: 10, CHA: 10 };
  }

  function adjustPointBuy(key: AbilityKey, delta: number) {
    const curr = baseStats[key];
    const next = curr + delta;
    if (next < 8 || next > 15) return;
    const costDiff = (POINT_BUY_COST[next] ?? 0) - (POINT_BUY_COST[curr] ?? 0);
    if (pointBuySpent + costDiff > 27) return;
    baseStats = { ...baseStats, [key]: next };
  }

  function rollAllStats4d6() {
    attrMethod = 'rolled';
    const rollOne = () => {
      const dice = [1, 2, 3, 4].map(() => Math.floor(Math.random() * 6) + 1);
      dice.sort((a, b) => b - a);
      return dice[0] + dice[1] + dice[2];
    };
    const pool = [rollOne(), rollOne(), rollOne(), rollOne(), rollOne(), rollOne()].sort(
      (a, b) => b - a
    );
    rolledPool = pool;
    rolledAssign = { STR: 0, DEX: 1, CON: 2, INT: 3, WIS: 4, CHA: 5 };
  }

  function swapRolledSlot(targetKey: AbilityKey, nextSlot: number) {
    const oldSlot = rolledAssign[targetKey];
    const otherKey = ABILITIES.find((a) => a.k !== targetKey && rolledAssign[a.k] === nextSlot)?.k;
    const copy = { ...rolledAssign, [targetKey]: nextSlot };
    if (otherKey) copy[otherKey] = oldSlot;
    rolledAssign = copy;
  }

  function toggleValidatedSkill(skillId: string) {
    if (freeSkillMode) {
      const curr = mergedSkills[skillId] ?? 0;
      const next = (curr + 1) % 3;
      const copy = { ...manualSkills };
      if (next === 0) delete copy[skillId];
      else copy[skillId] = next;
      manualSkills = copy;
      return;
    }

    // Fija por trasfondo o raza
    if (fixedSkillsSet.has(skillId)) return;

    // Quitar si ya estaba en clase o raza libre
    if (classSelectedSkills.includes(skillId)) {
      classSelectedSkills = classSelectedSkills.filter((s) => s !== skillId);
      expertiseSkills = expertiseSkills.filter((s) => s !== skillId);
      return;
    }
    if (racialFreeSelectedSkills.includes(skillId)) {
      racialFreeSelectedSkills = racialFreeSelectedSkills.filter((s) => s !== skillId);
      expertiseSkills = expertiseSkills.filter((s) => s !== skillId);
      return;
    }

    // Añadir respetando clase primero, luego habilidades libres raciales
    const isClassAllowed = selectedClass.allowedSkills.includes(skillId);
    if (isClassAllowed && classSelectedSkills.length < selectedClass.skillCount) {
      classSelectedSkills = [...classSelectedSkills, skillId];
      return;
    }
    const freeMax = selectedRace.extraSkillChoices ?? 0;
    if (racialFreeSelectedSkills.length < freeMax) {
      racialFreeSelectedSkills = [...racialFreeSelectedSkills, skillId];
    }
  }

  function toggleExpertise(skillId: string) {
    if (!mergedSkills[skillId]) return;
    if (expertiseSkills.includes(skillId)) {
      expertiseSkills = expertiseSkills.filter((s) => s !== skillId);
    } else if (expertiseSkills.length < maxExpertise) {
      expertiseSkills = [...expertiseSkills, skillId];
    }
  }

  function toggleWeapon(wId: string) {
    if (selectedWeaponIds.includes(wId)) {
      selectedWeaponIds = selectedWeaponIds.filter((x) => x !== wId);
    } else {
      selectedWeaponIds = [...selectedWeaponIds, wId];
    }
  }

  function toggleSpell(spId: string) {
    if (selectedSpellIds.includes(spId)) {
      selectedSpellIds = selectedSpellIds.filter((x) => x !== spId);
    } else {
      selectedSpellIds = [...selectedSpellIds, spId];
    }
  }

  function fmtMod(n: number): string {
    return n >= 0 ? `+${n}` : `${n}`;
  }

  async function handlePdfFileChange(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    pdfStatusMsg = 'Leyendo archivo PDF...';
    try {
      const buf = await file.arrayBuffer();
      const rawText = await extractTextFromPdfBuffer(buf);
      lastExtractedPdfText = rawText;
      const parsed = parseCharacterPdfText(rawText);
      importedPdf = parsed;
      pdfStatusMsg = `✅ Ficha detectada: ${parsed.summary}`;
    } catch (err) {
      pdfStatusMsg =
        err instanceof Error ? `❌ Error leyendo PDF: ${err.message}` : '❌ No se pudo leer el PDF';
    }
    input.value = '';
  }

  function handleParsePastedPdf() {
    if (!pdfPasteText.trim()) return;
    lastExtractedPdfText = pdfPasteText;
    const parsed = parseCharacterPdfText(pdfPasteText);
    importedPdf = parsed;
    pdfStatusMsg = `✅ Texto analizado: ${parsed.summary}`;
    showPdfPaste = false;
  }

  function handleLoadFusPreset() {
    const preset = buildFusRohDhaPreset();
    importedPdf = preset;
    pdfStatusMsg = `✅ Ficha PDF cargada: ${preset.summary}`;
  }

  function deployImportedPdf() {
    if (!importedPdf) return;
    const gs = Math.max(20, gridSize || 50);
    const visionPx = (Math.max(30, importedPdf.vision_range_ft) / 5) * gs;
    onCreateCharacter({
      label: importedPdf.label,
      color: importedPdf.color,
      size: importedPdf.size,
      layer: isGm ? tokenLayer : 'tokens',
      hp: importedPdf.hp,
      max_hp: importedPdf.max_hp,
      ac: importedPdf.ac,
      vision_range: visionPx,
      avatar,
      sheet: importedPdf.sheet,
    });
    onClose();
  }

  function applyImportedToWizard() {
    if (!importedPdf) return;
    charName = importedPdf.label;
    level = importedPdf.sheet.level ?? 1;
    attrMethod = 'manual';
    baseStats = {
      STR: importedPdf.sheet.str,
      DEX: importedPdf.sheet.dex,
      CON: importedPdf.sheet.con,
      INT: importedPdf.sheet.int,
      WIS: importedPdf.sheet.wis,
      CHA: importedPdf.sheet.cha,
    };
    freeSkillMode = true;
    manualSkills = { ...(importedPdf.sheet.skill_proficiencies ?? {}) };
    tokenColor = importedPdf.color;
    importedPdf = null;
    pdfStatusMsg = '📝 Datos cargados en el asistente (Modo manual activado).';
  }

  function handleAvatarUpload(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;

    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result !== 'string') return;
      const img = new Image();
      img.onload = () => {
        const MAX_DIM = 256;
        let { width, height } = img;
        if (width > MAX_DIM || height > MAX_DIM) {
          const ratio = Math.min(MAX_DIM / width, MAX_DIM / height);
          width = Math.round(width * ratio);
          height = Math.round(height * ratio);
        }
        const canvas = document.createElement('canvas');
        canvas.width = width;
        canvas.height = height;
        const ctx = canvas.getContext('2d');
        if (ctx) {
          ctx.drawImage(img, 0, 0, width, height);
          avatar = canvas.toDataURL('image/webp', 0.85);
        }
      };
      img.src = reader.result;
    };
    reader.readAsDataURL(file);
    input.value = '';
  }

  function handleFinishUniversal() {
    const gs = Math.max(20, gridSize || 50);
    const visionPx = (Math.max(10, Number(uniVisionFt) || 60) / 5) * gs;
    const maxHp = Math.max(1, Number(uniHp) || 20);
    const sheet: CharacterSheet = {
      race_class: uniSubtitle.trim() || 'Sistema Universal',
      level: 1,
      race: 'Universal',
      class_name: uniSubtitle.trim() || 'Genérico',
      subclass: '',
      background: '',
      hit_die: 8,
      hit_dice_used: 0,
      str: 10,
      dex: 10,
      con: 10,
      int: 10,
      wis: 10,
      cha: 10,
      proficiency: 0,
      speed: Number(uniSpeed) || 30,
      save_proficiencies: [],
      skill_proficiencies: {},
      spellcasting_ability: '',
      pact_magic: false,
      spell_slots: [],
      spells: [],
      resources: [],
      inventory: [],
      currency: { cp: 0, sp: 0, ep: 0, gp: 0, pp: 0 },
      armor_type: 'custom',
      armor_base_ac: Number(uniAc) || 10,
      shield_equipped: false,
      death_saves_success: 0,
      death_saves_fail: 0,
      feats: [],
      use_spell_points: false,
      spell_points_current: 0,
      spell_points_max: 0,
      notes: uniNotes,
      actions: uniActions.map((a) => ({
        id: a.id,
        name: a.name,
        attack_bonus: Number(a.bonus) || 0,
        damage_formula: a.formula.trim() || '1d6',
        multiattack_reps: 0,
        recharge: null,
        recharged: true,
        folder: 'Universal',
      })),
    };
    onCreateCharacter({
      label: charName.trim() || 'Personaje',
      color: tokenColor,
      size: tokenSize,
      layer: isGm ? tokenLayer : 'tokens',
      hp: maxHp,
      max_hp: maxHp,
      ac: Number(uniAc) || 10,
      vision_range: visionPx,
      avatar,
      sheet,
    });
    onClose();
  }

  function handleFinish() {
    const strMod = abilityMod(finalStats.STR);
    const dexMod = abilityMod(finalStats.DEX);
    const chaMod = abilityMod(finalStats.CHA);

    const actions: SheetAction[] = [];
    const inventory: InventoryItem[] = [];

    if (selectedArmor.weight > 0) {
      inventory.push({
        id: crypto.randomUUID(),
        name: selectedArmor.name.split(' (')[0],
        quantity: 1,
        weight: selectedArmor.weight,
        equipped: true,
        attuned: false,
      });
    }
    if (useShield) {
      inventory.push({
        id: crypto.randomUUID(),
        name: 'Escudo (+2 CA)',
        quantity: 1,
        weight: 6,
        equipped: true,
        attuned: false,
      });
    }

    const extraPrimary = extraAttacksForClass(classId, level);
    const extraSec = enableMulticlass ? extraAttacksForClass(secondaryClassId, secondaryLevel) : 1;
    const extraAttack = Math.max(extraPrimary, extraSec);
    const multiReps = extraAttack >= 2 ? extraAttack : 0;

    for (const wId of selectedWeaponIds) {
      const w = WEAPONS_5E.find((x) => x.id === wId);
      if (!w) continue;
      const statUsed = w.ranged
        ? dexMod
        : w.finesse
          ? Math.max(strMod, dexMod)
          : strMod;
      const atkBonus = statUsed + pb;
      const dmgMod = statUsed >= 0 ? `+${statUsed}` : `${statUsed}`;

      actions.push({
        id: crypto.randomUUID(),
        name: w.name,
        attack_bonus: atkBonus,
        damage_formula: statUsed === 0 ? w.dice : `${w.dice}${dmgMod}`,
        multiattack_reps: actions.length === 0 ? multiReps : 0,
        recharge: null,
        recharged: true,
      });

      inventory.push({
        id: crypto.randomUUID(),
        name: w.name,
        quantity: 1,
        weight: w.weight,
        equipped: true,
        attuned: false,
      });
    }

    if (raceId === 'dragonborn') {
      actions.push({
        id: crypto.randomUUID(),
        name: 'Arma de Aliento (Cono/Línea)',
        attack_bonus: 0,
        damage_formula: totalLevel >= 11 ? '4d6' : totalLevel >= 6 ? '3d6' : '2d6',
        multiattack_reps: 0,
        recharge: 'Descanso Corto',
        recharged: true,
      });
    }

    for (const item of selectedPack.items) {
      inventory.push({
        id: crypto.randomUUID(),
        name: item.name,
        quantity: item.quantity,
        weight: item.weight,
        equipped: false,
        attuned: false,
      });
    }

    const chosenSpells =
      effectiveCasterType !== 'none'
        ? allSpells.filter((sp) => selectedSpellIds.includes(sp.id)).map((sp) => ({
            ...sp,
            id: crypto.randomUUID(),
          }))
        : [];

    const gs = Math.max(20, gridSize || 50);
    const visionPx =
      selectedRace.darkvisionFt > 0
        ? (selectedRace.darkvisionFt / 5) * gs
        : 5 * gs;

    const chosenFeats = compParsed.feats.filter((f) => selectedFeatNames.includes(f.name));
    const speedBonus = chosenFeats.reduce((acc, f) => acc + (f.mechanics.speed_bonus ?? 0), 0);
    const resources = [
      ...buildClassResources(classId, level, chaMod),
      ...(enableMulticlass ? buildClassResources(secondaryClassId, secondaryLevel, chaMod) : []),
    ];
    for (const f of chosenFeats) {
      if (f.mechanics.resource) {
        resources.push({
          id: crypto.randomUUID(),
          name: f.mechanics.resource.name,
          current: f.mechanics.resource.max,
          max: f.mechanics.resource.max,
          reset_on: f.mechanics.resource.reset_on,
        });
      }
    }
    const chosenSubObj = compParsed.subclasses.find((s) => s.name === subclass);
    if (chosenSubObj?.mechanics?.resource) {
      resources.push({
        id: crypto.randomUUID(),
        name: chosenSubObj.mechanics.resource.name,
        current: chosenSubObj.mechanics.resource.max,
        max: chosenSubObj.mechanics.resource.max,
        reset_on: chosenSubObj.mechanics.resource.reset_on,
      });
    }

    const casterLvl =
      selectedClass.casterType !== 'none'
        ? level
        : enableMulticlass && secondaryClass.casterType !== 'none'
          ? secondaryLevel
          : totalLevel;

    const spellPointsMax =
      useSpellPoints && effectiveCasterType !== 'none' && effectiveCasterType !== 'pact'
        ? calcSpellPointsMax(casterLvl, effectiveCasterType)
        : 0;

    const classDisplay = enableMulticlass
      ? `${selectedClass.name} ${level} / ${secondaryClass.name} ${secondaryLevel}`
      : `${selectedClass.name} ${level}`;

    const sheet: CharacterSheet = {
      race_class: `${selectedRace.name} ${classDisplay}`,
      level: totalLevel,
      race: selectedRace.name,
      class_name: classDisplay,
      subclass,
      background: selectedBg.name,
      hit_die: selectedClass.hitDie,
      hit_dice_used: 0,
      str: finalStats.STR,
      dex: finalStats.DEX,
      con: finalStats.CON,
      int: finalStats.INT,
      wis: finalStats.WIS,
      cha: finalStats.CHA,
      proficiency: pb,
      speed: selectedRace.speed + speedBonus,
      save_proficiencies: [...selectedClass.saves],
      skill_proficiencies: mergedSkills,
      spellcasting_ability: effectiveSpellAbility,
      pact_magic: effectiveCasterType === 'pact',
      spell_slots: buildSpellSlots(effectiveCasterType, casterLvl),
      spells: chosenSpells,
      resources,
      inventory,
      currency: { cp: 0, sp: 0, ep: 0, gp: selectedBg.gp, pp: 0 },
      armor_type: selectedArmor.armorType,
      armor_base_ac: selectedArmor.baseAc,
      shield_equipped: useShield,
      death_saves_success: 0,
      death_saves_fail: 0,
      feats: selectedFeatNames,
      use_spell_points: useSpellPoints && spellPointsMax > 0,
      spell_points_current: spellPointsMax,
      spell_points_max: spellPointsMax,
      notes: `${selectedRace.traits}\nTrasfondo: ${selectedBg.name}. Subclase: ${subclass}.${
        selectedFeatNames.length ? `\nDotes: ${selectedFeatNames.join(', ')}.` : ''
      }`,
      actions,
    };

    onCreateCharacter({
      label: charName.trim() || 'Héroe',
      color: tokenColor,
      size: tokenSize,
      layer: isGm ? tokenLayer : 'tokens',
      hp: computedMaxHp,
      max_hp: computedMaxHp,
      ac: computedAc,
      vision_range: visionPx,
      avatar,
      sheet,
    });
    onClose();
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="creator-modal"
    role="dialog"
    aria-label="Creador de Personajes paso a paso"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="creator-header">
      <div>
        <h2>{systemMode === 'dnd5e' ? 'Creador de Personaje D&D 5e' : 'Ficha Genérica (Sistema Universal)'}</h2>
        <div class="mode-switch">
          <button
            type="button"
            class:active={systemMode === 'dnd5e'}
            onclick={() => (systemMode = 'dnd5e')}
          >
            🐉 D&amp;D 5e
          </button>
          <button
            type="button"
            class:active={systemMode === 'universal'}
            onclick={() => (systemMode = 'universal')}
          >
            🌐 Sistema Universal
          </button>
        </div>
      </div>
      <div class="header-tools">
        <input
          type="file"
          accept=".pdf,application/pdf"
          class="hidden-file"
          bind:this={pdfFileEl}
          onchange={handlePdfFileChange}
        />
        <button type="button" class="btn-sm primary" onclick={() => pdfFileEl?.click()}>
          📄 Importar Ficha PDF
        </button>
        <button type="button" class="btn-sm" onclick={() => (showPdfPaste = !showPdfPaste)}>
          📋 Pegar texto PDF
        </button>
        <button
          type="button"
          class="btn-sm"
          onclick={handleLoadFusPreset}
          title="Cargar ficha PDF de ejemplo: Fus'roh'dha (Paladín 2 / Guerrero 1)"
        >
          🐉 Ficha Fus'roh'dha
        </button>
        <button type="button" class="close-btn" onclick={onClose}>✕</button>
      </div>
    </header>

    {#if showPdfPaste}
      <div class="pdf-paste-box">
        <textarea
          rows="4"
          bind:value={pdfPasteText}
          placeholder="Pega aquí el texto copiado de una ficha PDF de Nivel20 o D&D 5e..."
        ></textarea>
        <div class="pdf-paste-actions">
          <button type="button" class="btn-sm primary" onclick={handleParsePastedPdf}>
            Analizar texto
          </button>
          <button type="button" class="btn-sm" onclick={() => (showPdfPaste = false)}>Cancelar</button>
        </div>
      </div>
    {/if}

    {#if pdfStatusMsg}
      <div class="pdf-banner">
        <span>{pdfStatusMsg}</span>
        {#if importedPdf}
          <div class="pdf-banner-btns">
            <button type="button" class="btn-sm finish" onclick={deployImportedPdf}>
              ✨ Desplegar Ficha en Mesa
            </button>
            <button type="button" class="btn-sm" onclick={applyImportedToWizard}>
              📝 Editar en Asistente
            </button>
          </div>
        {/if}
      </div>
    {/if}

    {#if systemMode === 'universal'}
      <div class="creator-body">
        <div class="uni-grid">
          <label class="field">
            <span>Nombre del personaje</span>
            <input type="text" bind:value={charName} placeholder="Ej. Investigador" />
          </label>
          <label class="field">
            <span>Sistema / Rol / Arquetipo</span>
            <input type="text" bind:value={uniSubtitle} placeholder="Ej. La Llamada · Fate · PF2" />
          </label>
          <label class="field">
            <span>PG / Salud Máx</span>
            <input type="number" min="1" bind:value={uniHp} />
          </label>
          <label class="field">
            <span>Defensa / CA</span>
            <input type="number" bind:value={uniAc} />
          </label>
          <label class="field">
            <span>Velocidad (ft)</span>
            <input type="number" min="0" bind:value={uniSpeed} />
          </label>
          <label class="field">
            <span>Visión (ft)</span>
            <input type="number" min="5" bind:value={uniVisionFt} />
          </label>
        </div>

        <div class="uni-sec">
          <strong>⚡ Acciones y Tiradas personalizadas</strong>
          <div class="uni-acts-list">
            {#each uniActions as act (act.id)}
              <div class="uni-act-row">
                <span><strong>{act.name}</strong> · 1d20{fmtMod(act.bonus)} · {act.formula}</span>
                <button
                  type="button"
                  class="btn-sm"
                  onclick={() => (uniActions = uniActions.filter((x) => x.id !== act.id))}
                >
                  ✕
                </button>
              </div>
            {/each}
          </div>
          <div class="uni-act-add">
            <input type="text" placeholder="Nombre (ej. Cordura, Disparo)" bind:value={uniNewActName} />
            <input type="number" bind:value={uniNewActBonus} title="Bono d20" />
            <input type="text" placeholder="Fórmula (ej. 1d100)" bind:value={uniNewActFormula} />
            <button
              type="button"
              class="btn-sm primary"
              onclick={() => {
                if (!uniNewActName.trim()) return;
                uniActions = [
                  ...uniActions,
                  {
                    id: crypto.randomUUID(),
                    name: uniNewActName.trim(),
                    bonus: Number(uniNewActBonus) || 0,
                    formula: uniNewActFormula.trim() || '1d6',
                  },
                ];
                uniNewActName = '';
              }}
            >
              + Añadir
            </button>
          </div>
        </div>

        <div class="uni-sec">
          <div class="uni-notes-head">
            <strong>📝 Notas / Contenido de ficha</strong>
            {#if lastExtractedPdfText.trim()}
              <button
                type="button"
                class="btn-sm"
                onclick={() => (uniNotes = lastExtractedPdfText.slice(0, 4000))}
              >
                📋 Volcar texto del PDF importado
              </button>
            {/if}
          </div>
          <textarea
            rows="6"
            bind:value={uniNotes}
            placeholder="Atributos libres, habilidades, equipo o texto de ficha PDF de cualquier sistema..."
          ></textarea>
        </div>
      </div>

      <footer class="creator-footer">
        <button type="button" class="btn-nav" onclick={onClose}>Cancelar</button>
        <div class="live-summary">
          <strong>{charName || 'Personaje'}</strong> · {uniSubtitle} · PG {uniHp} · Def {uniAc}
        </div>
        <button type="button" class="btn-nav finish" onclick={handleFinishUniversal}>
          🌐 Crear Ficha Universal
        </button>
      </footer>
    {:else}
    <nav class="stepper">
      {#each STEPS as label, idx}
        <button
          type="button"
          class="step-pill"
          class:active={step === idx}
          class:done={idx < step}
          onclick={() => (step = idx)}
        >
          {label}
        </button>
      {/each}
    </nav>

    <div class="creator-body">
      {#if step === 0}
        <div class="step-pane">
          <div class="origin-top-row">
            <label class="field flex-2">
              <span>Nombre del Personaje</span>
              <input type="text" bind:value={charName} placeholder="Ej. Thalion, Fus'roh'dha..." />
            </label>
            <label class="feat-chip tasha-toggle">
              <input type="checkbox" bind:checked={useTashaOrigin} />
              <span>Regla Tasha: +2 / +1 a elección</span>
            </label>
          </div>

          {#if useTashaOrigin}
            <div class="racial-pick-bar">
              <span>Bonos de Origen (+2 / +1 distintos):</span>
              <select bind:value={tashaPlus2}>
                {#each ABILITIES as ab (ab.k)}
                  <option value={ab.k}>+2 {ab.short} ({ab.label})</option>
                {/each}
              </select>
              <select bind:value={tashaPlus1}>
                {#each ABILITIES.filter((a) => a.k !== tashaPlus2) as ab (ab.k)}
                  <option value={ab.k}>+1 {ab.short} ({ab.label})</option>
                {/each}
              </select>
            </div>
          {:else if (selectedRace.freeAbilityChoices ?? 0) > 0}
            <div class="racial-pick-bar">
              <span>{selectedRace.name} (+1 a dos atributos distintos):</span>
              <select bind:value={freeRacePickA}>
                {#each ABILITIES.filter((a) => !(selectedRace.id === 'half_elf' && a.k === 'CHA')) as ab (ab.k)}
                  <option value={ab.k}>+1 {ab.short}</option>
                {/each}
              </select>
              <select bind:value={freeRacePickB}>
                {#each ABILITIES.filter((a) => a.k !== freeRacePickA && !(selectedRace.id === 'half_elf' && a.k === 'CHA')) as ab (ab.k)}
                  <option value={ab.k}>+1 {ab.short}</option>
                {/each}
              </select>
            </div>
          {/if}

          <div class="two-col">
            <div class="card-select-list">
              <div class="sec-title">Raza / Especie ({allRaces.length})</div>
              <div class="scroll-cards">
                {#each allRaces as r (r.id)}
                  <button
                    type="button"
                    class="choice-card"
                    class:selected={raceId === r.id}
                    onclick={() => handleRaceChange(r.id)}
                  >
                    <div class="choice-top">
                      <strong>{r.name}</strong>
                      <span>{r.speed} ft {r.darkvisionFt ? `· Visión ${r.darkvisionFt}ft` : ''}</span>
                    </div>
                    <div class="choice-sub">{r.traits}</div>
                  </button>
                {/each}
              </div>
            </div>

            <div class="card-select-list">
              <div class="sec-title">Trasfondo ({allBackgrounds.length})</div>
              <div class="scroll-cards">
                {#each allBackgrounds as b (b.id)}
                  <button
                    type="button"
                    class="choice-card"
                    class:selected={bgId === b.id}
                    onclick={() => (bgId = b.id)}
                  >
                    <div class="choice-top">
                      <strong>{b.name}</strong>
                      <span>{b.gp} PO · {b.feature ?? 'Trasfondo'}</span>
                    </div>
                    <div class="choice-sub">
                      Competencias: {b.skills
                        .map((s) => SKILLS_5E.find((k) => k.id === s)?.name ?? s)
                        .join(', ')}
                    </div>
                  </button>
                {/each}
              </div>
            </div>
          </div>
        </div>
      {:else if step === 1}
        <div class="step-pane">
          <div class="row-top">
            <label class="field">
              <span>Nivel Clase Principal</span>
              <input type="number" min="1" max={enableMulticlass ? 19 : 20} bind:value={level} />
            </label>
            <label class="field flex-2">
              <span>Subclase / Arquetipo</span>
              <select bind:value={subclass}>
                {#each classSubclasses as sc}
                  <option value={sc}>{sc}</option>
                {/each}
              </select>
            </label>
            <div class="summary-chip">
              <span>Nivel Total: <strong>{totalLevel}</strong></span>
              <span>Dado Golpe: <strong>d{selectedClass.hitDie}</strong></span>
              <span>Comp.: <strong>+{pb}</strong></span>
              <span>HP: <strong>{computedMaxHp}</strong></span>
            </div>
          </div>

          <div class="multiclass-bar">
            <label class="feat-chip">
              <input type="checkbox" bind:checked={enableMulticlass} />
              <span>Activar Multiclase (ej. Paladín 2 / Guerrero 1)</span>
            </label>
            {#if enableMulticlass}
              <select bind:value={secondaryClassId}>
                {#each CLASSES_5E.filter((c) => c.id !== classId) as c2 (c2.id)}
                  <option value={c2.id}>{c2.name} (d{c2.hitDie})</option>
                {/each}
              </select>
              <label class="inline-num">
                <span>Nv:</span>
                <input
                  type="number"
                  min="1"
                  max={Math.max(1, 20 - level)}
                  bind:value={secondaryLevel}
                />
              </label>
            {/if}
          </div>

          <div class="class-grid">
            {#each CLASSES_5E as cls (cls.id)}
              <button
                type="button"
                class="choice-card"
                class:selected={classId === cls.id}
                onclick={() => handleClassChange(cls.id)}
              >
                <div class="choice-top">
                  <strong>{cls.name}</strong>
                  <span>d{cls.hitDie} · {cls.skillCount} hab.</span>
                </div>
                <div class="choice-sub">
                  Salv: {cls.saves.join(', ')}
                  {#if cls.casterType !== 'none'}
                    · Magia ({cls.spellAbility})
                  {/if}
                </div>
              </button>
            {/each}
          </div>

          {#if compParsed.feats.length > 0}
            <div class="feat-picker">
              <div class="feat-title">Dotes del Compendio (opcional — aplican mecánicas automáticas)</div>
              <div class="feat-chips">
                {#each compParsed.feats as feat (feat.id)}
                  <label class="feat-chip">
                    <input
                      type="checkbox"
                      checked={selectedFeatNames.includes(feat.name)}
                      onchange={() => {
                        if (selectedFeatNames.includes(feat.name)) {
                          selectedFeatNames = selectedFeatNames.filter((n) => n !== feat.name);
                        } else {
                          selectedFeatNames = [...selectedFeatNames, feat.name];
                        }
                      }}
                    />
                    <span title={feat.description}>{feat.name}</span>
                  </label>
                {/each}
              </div>
            </div>
          {/if}

          {#if effectiveCasterType !== 'none' && effectiveCasterType !== 'pact'}
            <label class="feat-chip" style="margin-top: 0.4rem;">
              <input type="checkbox" bind:checked={useSpellPoints} />
              <span>Usar <strong>Puntos de Conjuro (DMG)</strong> en lugar de espacios ({calcSpellPointsMax(totalLevel, effectiveCasterType)} pts)</span>
            </label>
          {/if}
        </div>
      {:else if step === 2}
        <div class="step-pane">
          <div class="method-bar">
            <button
              type="button"
              class="btn-sm"
              class:active={attrMethod === 'standard'}
              onclick={applyStandardArray}
            >
              Matriz Estándar (15,14,13,12,10,8)
            </button>
            <button
              type="button"
              class="btn-sm"
              class:active={attrMethod === 'pointbuy'}
              onclick={applyPointBuy}
            >
              Compra de Puntos ({27 - pointBuySpent} / 27 restantes)
            </button>
            <button
              type="button"
              class="btn-sm"
              class:active={attrMethod === 'rolled'}
              onclick={rollAllStats4d6}
            >
              🎲 Tirar 4d6kh3
            </button>
            <button
              type="button"
              class="btn-sm"
              class:active={attrMethod === 'manual'}
              onclick={() => (attrMethod = 'manual')}
            >
              🔓 Manual / Libre
            </button>
          </div>

          {#if attrMethod === 'rolled'}
            <div class="skills-hint">
              <span>Dados obtenidos (4d6 descarta el menor): <strong>{rolledPool.join(', ')}</strong>. Asigna cada resultado a un atributo (intercambio automático).</span>
            </div>
          {:else if attrMethod === 'standard'}
            <div class="skills-hint">
              <span>Asigna los 6 valores estándar sin repetir; elegir un valor ya usado los intercambia automáticamente.</span>
            </div>
          {:else if attrMethod === 'pointbuy'}
            <div class="skills-hint">
              <span>Rango permitido <strong>8 a 15</strong> con presupuesto máximo de <strong>27 puntos</strong> (14 cuesta 7, 15 cuesta 9).</span>
            </div>
          {/if}

          <div class="ability-builder-grid">
            {#each ABILITIES as item (item.k)}
              {@const bonus = racialBonuses[item.k]}
              {@const baseVal = effectiveBaseStats[item.k]}
              {@const total = finalStats[item.k]}
              {@const nextCost = (POINT_BUY_COST[baseVal + 1] ?? 99) - (POINT_BUY_COST[baseVal] ?? 0)}
              <div class="ab-card">
                <span class="ab-label">{item.label} ({item.short})</span>

                {#if attrMethod === 'standard'}
                  <select
                    value={baseStats[item.k]}
                    onchange={(e) => swapStandardValue(item.k, Number((e.currentTarget as HTMLSelectElement).value))}
                  >
                    {#each STANDARD_ARRAY as val}
                      <option value={val}>{val}</option>
                    {/each}
                  </select>
                {:else if attrMethod === 'pointbuy'}
                  <div class="pb-controls">
                    <button
                      type="button"
                      class="pb-btn"
                      disabled={baseVal <= 8}
                      onclick={() => adjustPointBuy(item.k, -1)}
                    >
                      −
                    </button>
                    <strong class="pb-val">{baseVal}</strong>
                    <button
                      type="button"
                      class="pb-btn"
                      disabled={baseVal >= 15 || pointBuySpent + nextCost > 27}
                      onclick={() => adjustPointBuy(item.k, 1)}
                    >
                      +
                    </button>
                  </div>
                {:else if attrMethod === 'rolled'}
                  <select
                    value={rolledAssign[item.k]}
                    onchange={(e) => swapRolledSlot(item.k, Number((e.currentTarget as HTMLSelectElement).value))}
                  >
                    {#each rolledPool as val, idx}
                      <option value={idx}>Dado #{idx + 1}: {val}</option>
                    {/each}
                  </select>
                {:else}
                  <input type="number" min="3" max="20" bind:value={baseStats[item.k]} />
                {/if}

                <div class="ab-breakdown">
                  Base {baseVal} {bonus > 0 ? `+ ${bonus} origen` : ''}
                </div>
                <div class="ab-final">
                  <strong>{total}</strong> ({fmtMod(abilityMod(total))})
                </div>
              </div>
            {/each}
          </div>
        </div>
      {:else if step === 3}
        <div class="step-pane">
          <div class="skills-hint">
            <div>
              <strong>{selectedClass.name}:</strong> elige {classSelectedSkills.length}/{selectedClass.skillCount} habilidades permitidas
              {#if (selectedRace.extraSkillChoices ?? 0) > 0}
                · <strong>{selectedRace.name}:</strong> {racialFreeSelectedSkills.length}/{selectedRace.extraSkillChoices} libres
              {/if}
              {#if maxExpertise > 0}
                · <strong>Pericia:</strong> {expertiseSkills.length}/{maxExpertise}
              {/if}
              · Percepción Pasiva: <strong>{passivePerception}</strong>
            </div>
            <label class="feat-chip">
              <input type="checkbox" bind:checked={freeSkillMode} />
              <span>🔓 Modo Libre</span>
            </label>
          </div>

          <div class="skills-grid">
            {#each SKILLS_5E as sk (sk.id)}
              {@const rank = mergedSkills[sk.id] ?? 0}
              {@const total = abilityMod(finalStats[sk.ability]) + rank * pb}
              {@const isBg = selectedBg.skills.includes(sk.id)}
              {@const isRaceFixed = (selectedRace.racialSkills ?? []).includes(sk.id)}
              {@const isClassAllowed = selectedClass.allowedSkills.includes(sk.id)}
              {@const isPicked = classSelectedSkills.includes(sk.id) || racialFreeSelectedSkills.includes(sk.id)}
              {@const canPickNew =
                freeSkillMode ||
                isPicked ||
                (!isBg &&
                  !isRaceFixed &&
                  ((isClassAllowed && classSelectedSkills.length < selectedClass.skillCount) ||
                    racialFreeSelectedSkills.length < (selectedRace.extraSkillChoices ?? 0)))}
              <div class="skill-row-wrap">
                <button
                  type="button"
                  class="skill-btn"
                  class:prof={rank === 1}
                  class:exp={rank === 2}
                  class:locked={isBg || isRaceFixed}
                  disabled={!freeSkillMode && (isBg || isRaceFixed || !canPickNew)}
                  onclick={() => toggleValidatedSkill(sk.id)}
                  title={isBg
                    ? 'Otorgada por Trasfondo'
                    : isRaceFixed
                      ? 'Otorgada por Raza'
                      : isClassAllowed
                        ? `Permitida por ${selectedClass.name}`
                        : (selectedRace.extraSkillChoices ?? 0) > 0
                          ? `Disponible como elección racial (${selectedRace.name})`
                          : `No pertenece a la lista de ${selectedClass.name}`}
                >
                  <span class="sk-badge">
                    {rank === 2 ? '★×2' : rank === 1 ? '●' : '○'}
                  </span>
                  <span class="sk-name">
                    {sk.name} <small>({sk.ability})</small>
                    {#if isBg}
                      <em class="src-tag">Trasf.</em>
                    {:else if isRaceFixed}
                      <em class="src-tag">Raza</em>
                    {:else if isClassAllowed}
                      <em class="src-tag cls">{selectedClass.name.slice(0, 4)}</em>
                    {/if}
                  </span>
                  <strong>{fmtMod(total)}</strong>
                </button>
                {#if !freeSkillMode && maxExpertise > 0 && rank >= 1}
                  <button
                    type="button"
                    class="exp-mini"
                    class:active={expertiseSkills.includes(sk.id)}
                    onclick={() => toggleExpertise(sk.id)}
                    title="Alternar Pericia (×2 competencia)"
                  >
                    ×2
                  </button>
                {/if}
              </div>
            {/each}
          </div>
        </div>
      {:else if step === 4}
        <div class="step-pane">
          <div class="two-col">
            <div>
              <div class="sec-title">Armadura, Escudo y Paquete — CA: {computedAc}</div>
              <label class="field">
                <span>Tipo de Armadura ({ARMORS_5E.length})</span>
                <select bind:value={selectedArmorId}>
                  {#each ARMORS_5E as arm (arm.id)}
                    <option value={arm.id}>{arm.name}</option>
                  {/each}
                </select>
              </label>

              <label class="check-line">
                <input type="checkbox" bind:checked={useShield} />
                <span>Equipar Escudo (+2 CA)</span>
              </label>

              <label class="field" style="margin-top: 0.75rem;">
                <span>Paquete de Equipo Inicial</span>
                <select bind:value={selectedPackId}>
                  {#each GEAR_PACKS_5E as pk (pk.id)}
                    <option value={pk.id}>{pk.name} ({pk.items.length} objetos)</option>
                  {/each}
                </select>
              </label>
              <div class="pack-preview">
                {selectedPack.items.map((it) => `${it.quantity}× ${it.name}`).join(' · ')}
              </div>
            </div>

            <div>
              <div class="sec-title">Armas ({WEAPONS_5E.length} disponibles)</div>
              <div class="weapons-grid scroll-weapons">
                {#each WEAPONS_5E as w (w.id)}
                  <button
                    type="button"
                    class="choice-card compact"
                    class:selected={selectedWeaponIds.includes(w.id)}
                    onclick={() => toggleWeapon(w.id)}
                  >
                    <strong>{w.name}</strong>
                    <span>{w.dice} {w.finesse ? '· Sutil' : ''} {w.ranged ? '· Dist.' : ''}</span>
                  </button>
                {/each}
              </div>
            </div>
          </div>
        </div>
      {:else}
        <div class="step-pane">
          {#if effectiveCasterType !== 'none'}
            <div class="spell-filter-bar">
              <div class="sec-title">
                Grimorio ({allSpells.length} conjuros · {selectedClass.name} · {effectiveSpellAbility})
              </div>
              <div class="spell-filters">
                <input type="text" bind:value={spellSearch} placeholder="Buscar conjuro..." />
                <select bind:value={spellLevelFilter}>
                  <option value="all">Todos los niveles</option>
                  <option value="0">Trucos (0)</option>
                  <option value="1">Nivel 1</option>
                  <option value="2">Nivel 2</option>
                  <option value="3+">Nivel 3+</option>
                </select>
              </div>
            </div>
            <div class="spells-grid">
              {#each filteredSpells as sp (sp.id)}
                <button
                  type="button"
                  class="choice-card compact"
                  class:selected={selectedSpellIds.includes(sp.id)}
                  onclick={() => toggleSpell(sp.id)}
                >
                  <div class="choice-top">
                    <strong>{sp.name}</strong>
                    <span>{sp.level === 0 ? 'Truco' : `Nv ${sp.level}`}</span>
                  </div>
                  <div class="choice-sub">
                    {sp.damage_formula || sp.school}
                    {sp.concentration ? ' · Conc.' : ''}
                  </div>
                </button>
              {/each}
            </div>
          {:else}
            <div class="non-caster-note">
              Tu clase actual ({selectedClass.name} - {subclass}) es marcial y no requiere preparar conjuros iniciales (puedes activar Multiclase o añadir conjuros luego desde la ficha).
            </div>
          {/if}

          <div class="token-preview-bar">
            <button
              type="button"
              class="avatar-upload-circle"
              onclick={() => avatarFileEl?.click()}
              title="Subir imagen del personaje"
            >
              {#if sanitizeMediaUrl(avatar)}
                <img src={sanitizeMediaUrl(avatar)} alt={charName} referrerpolicy="no-referrer" />
              {:else}
                <span style:background={tokenColor}>{charName.slice(0, 2).toUpperCase()}</span>
              {/if}
            </button>
            <input
              type="file"
              accept="image/*"
              class="hidden-file"
              bind:this={avatarFileEl}
              onchange={handleAvatarUpload}
            />

            <div class="token-opts">
              <label class="field">
                <span>Color del Token</span>
                <input type="color" class="color-in" bind:value={tokenColor} />
              </label>
              <label class="field">
                <span>Tamaño</span>
                <select bind:value={tokenSize}>
                  <option value={1}>1x1 (Pequeño / Mediano)</option>
                  <option value={2}>2x2 (Grande)</option>
                </select>
              </label>
              {#if isGm}
                <label class="field">
                  <span>Capa</span>
                  <select bind:value={tokenLayer}>
                    {#each LAYER_MENU_ORDER as l (l.id)}
                      <option value={l.id}>{l.icon} {l.label}</option>
                    {/each}
                  </select>
                </label>
              {/if}
            </div>
          </div>
        </div>
      {/if}
    </div>

    <footer class="creator-footer">
      <button
        type="button"
        class="btn-nav"
        disabled={step === 0}
        onclick={() => (step = Math.max(0, step - 1))}
      >
        ◀ Anterior
      </button>
      <div class="live-summary">
        <strong>{charName || 'Héroe'}</strong> · {selectedRace.name} {selectedClass.name} {totalLevel} · HP {computedMaxHp} · CA {computedAc}
      </div>
      {#if step < STEPS.length - 1}
        <button type="button" class="btn-nav primary" onclick={() => (step += 1)}>
          Siguiente ▶
        </button>
      {:else}
        <button type="button" class="btn-nav finish" onclick={handleFinish}>
          ✨ Crear y Desplegar
        </button>
      {/if}
    </footer>
    {/if}
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(2, 6, 23, 0.78);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 115;
    padding: 1rem;
  }

  .creator-modal {
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 12px;
    width: 100%;
    max-width: 920px;
    height: 88vh;
    display: flex;
    flex-direction: column;
    box-shadow: 0 24px 55px rgba(0, 0, 0, 0.8);
    overflow: hidden;
  }

  .creator-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.75rem;
    padding: 0.75rem 1.1rem;
    background: #0b1120;
    border-bottom: 1px solid #1e293b;
    flex-wrap: wrap;
  }
  .creator-header h2 {
    margin: 0;
    font-size: 1.05rem;
    color: #f8fafc;
  }
  .header-tools {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
  }

  .close-btn {
    background: transparent;
    border: none;
    color: #94a3b8;
    font-size: 1.15rem;
    cursor: pointer;
  }

  .pdf-paste-box {
    padding: 0.65rem 1rem;
    background: #111c33;
    border-bottom: 1px solid #1e293b;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }
  .pdf-paste-box textarea {
    width: 100%;
    background: #020617;
    color: #f8fafc;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.45rem;
    font-size: 0.78rem;
  }
  .pdf-paste-actions {
    display: flex;
    gap: 0.4rem;
  }

  .pdf-banner {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.75rem;
    padding: 0.55rem 1rem;
    background: rgba(22, 101, 52, 0.25);
    border-bottom: 1px solid #22c55e;
    font-size: 0.8rem;
    color: #dcfce7;
    flex-wrap: wrap;
  }
  .pdf-banner-btns {
    display: flex;
    gap: 0.4rem;
  }

  .stepper {
    display: flex;
    gap: 0.35rem;
    padding: 0.55rem 1rem;
    background: #0b1120;
    border-bottom: 1px solid #1e293b;
    overflow-x: auto;
  }

  .step-pill {
    background: #1e293b;
    color: #94a3b8;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.32rem 0.65rem;
    font-size: 0.76rem;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }
  .step-pill.done {
    color: #cbd5e1;
    border-color: #475569;
  }
  .step-pill.active {
    background: #2563eb;
    border-color: #3b82f6;
    color: white;
  }

  .creator-body {
    flex: 1;
    overflow-y: auto;
    padding: 1rem;
  }

  .step-pane {
    display: flex;
    flex-direction: column;
    gap: 0.85rem;
  }

  .origin-top-row {
    display: flex;
    gap: 0.75rem;
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .tasha-toggle {
    height: 36px;
  }
  .racial-pick-bar {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    flex-wrap: wrap;
    background: #111c33;
    border: 1px solid #3b82f6;
    border-radius: 8px;
    padding: 0.5rem 0.75rem;
    font-size: 0.78rem;
    color: #dbeafe;
  }
  .racial-pick-bar select {
    width: auto;
  }

  .two-col {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.85rem;
  }

  .sec-title {
    font-size: 0.76rem;
    text-transform: uppercase;
    font-weight: 700;
    color: #38bdf8;
    margin-bottom: 0.35rem;
  }

  .card-select-list {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }

  .scroll-cards {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    max-height: 360px;
    overflow-y: auto;
    padding-right: 0.2rem;
  }

  .choice-card {
    background: #1e293b;
    border: 1px solid #334155;
    color: #f8fafc;
    border-radius: 8px;
    padding: 0.5rem 0.7rem;
    text-align: left;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }
  .choice-card:hover {
    border-color: #475569;
  }
  .choice-card.selected {
    background: #172554;
    border-color: #3b82f6;
    box-shadow: 0 0 0 1px #3b82f6;
  }
  .choice-card.compact {
    padding: 0.42rem 0.6rem;
  }

  .choice-top {
    display: flex;
    justify-content: space-between;
    font-size: 0.82rem;
    gap: 0.4rem;
  }
  .choice-top span {
    font-size: 0.72rem;
    color: #93c5fd;
  }
  .choice-sub {
    font-size: 0.72rem;
    color: #94a3b8;
  }

  .row-top {
    display: flex;
    gap: 0.75rem;
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .flex-2 {
    flex: 1;
    min-width: 180px;
  }

  .multiclass-bar {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    flex-wrap: wrap;
  }
  .multiclass-bar select {
    width: auto;
  }
  .inline-num {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.78rem;
    color: #cbd5e1;
  }
  .inline-num input {
    width: 64px;
  }

  .summary-chip {
    display: flex;
    gap: 0.75rem;
    background: #1e293b;
    border: 1px solid #334155;
    padding: 0.45rem 0.75rem;
    border-radius: 8px;
    font-size: 0.78rem;
    color: #cbd5e1;
  }

  .class-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.5rem;
  }

  .method-bar {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .btn-sm {
    background: #1e293b;
    color: #cbd5e1;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.36rem 0.7rem;
    font-size: 0.76rem;
    cursor: pointer;
  }
  .btn-sm.active,
  .btn-sm.primary {
    background: #2563eb;
    border-color: #3b82f6;
    color: white;
    font-weight: 600;
  }
  .btn-sm.finish {
    background: #16a34a;
    border-color: #22c55e;
    color: white;
    font-weight: 600;
  }

  .ability-builder-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.65rem;
  }

  .ab-card {
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.65rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.35rem;
  }
  .ab-label {
    font-size: 0.76rem;
    font-weight: 700;
    color: #94a3b8;
  }
  .ab-card input {
    width: 68px !important;
    text-align: center;
    font-size: 0.95rem !important;
    font-weight: 700;
  }
  .pb-controls {
    display: flex;
    align-items: center;
    gap: 0.55rem;
  }
  .pb-btn {
    width: 28px;
    height: 28px;
    border-radius: 6px;
    background: #0f172a;
    border: 1px solid #475569;
    color: #f8fafc;
    font-weight: 700;
    cursor: pointer;
  }
  .pb-btn:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }
  .pb-val {
    font-size: 1.05rem;
    min-width: 24px;
    text-align: center;
    color: #f8fafc;
  }
  .ab-breakdown {
    font-size: 0.7rem;
    color: #94a3b8;
  }
  .ab-final {
    font-size: 0.95rem;
    color: #38bdf8;
  }

  .skills-hint {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.5rem 0.75rem;
    font-size: 0.76rem;
    color: #cbd5e1;
    flex-wrap: wrap;
  }

  .skills-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.4rem;
  }

  .skill-row-wrap {
    display: flex;
    align-items: stretch;
    gap: 0.2rem;
  }

  .skill-btn {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.35rem;
    background: #1e293b;
    border: 1px solid #334155;
    color: #cbd5e1;
    border-radius: 6px;
    padding: 0.4rem 0.55rem;
    font-size: 0.75rem;
    cursor: pointer;
  }
  .skill-btn:disabled:not(.locked) {
    opacity: 0.42;
    cursor: not-allowed;
  }
  .skill-btn.prof {
    border-color: #22c55e;
    background: rgba(34, 197, 94, 0.1);
    color: #f8fafc;
  }
  .skill-btn.exp {
    border-color: #eab308;
    background: rgba(234, 179, 8, 0.14);
    color: #fef08a;
  }
  .sk-name {
    flex: 1;
    text-align: left;
  }
  .sk-name small {
    color: #94a3b8;
  }
  .src-tag {
    font-style: normal;
    font-size: 0.62rem;
    background: #0f172a;
    color: #86efac;
    padding: 0.05rem 0.25rem;
    border-radius: 4px;
    margin-left: 0.2rem;
  }
  .src-tag.cls {
    color: #93c5fd;
  }
  .exp-mini {
    background: #1e293b;
    border: 1px solid #475569;
    color: #cbd5e1;
    border-radius: 6px;
    padding: 0 0.4rem;
    font-size: 0.7rem;
    font-weight: 700;
    cursor: pointer;
  }
  .exp-mini.active {
    background: #ca8a04;
    border-color: #facc15;
    color: #fff;
  }

  .pack-preview {
    margin-top: 0.4rem;
    font-size: 0.72rem;
    color: #94a3b8;
    background: #0b1120;
    border: 1px solid #1e293b;
    padding: 0.45rem;
    border-radius: 6px;
  }

  .scroll-weapons {
    max-height: 310px;
    overflow-y: auto;
    padding-right: 0.2rem;
  }

  .weapons-grid,
  .spells-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 0.4rem;
  }

  .spell-filter-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .spell-filters {
    display: flex;
    gap: 0.4rem;
  }
  .spell-filters input {
    width: 170px;
  }
  .spell-filters select {
    width: auto;
  }

  .check-line {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    margin-top: 0.65rem;
    font-size: 0.82rem;
    color: #e2e8f0;
    cursor: pointer;
  }

  .non-caster-note {
    background: #1e293b;
    border: 1px solid #334155;
    padding: 0.75rem;
    border-radius: 8px;
    font-size: 0.82rem;
    color: #94a3b8;
  }

  .token-preview-bar {
    display: flex;
    align-items: center;
    gap: 1rem;
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 0.85rem;
    margin-top: 0.4rem;
  }

  .avatar-upload-circle {
    width: 68px;
    height: 68px;
    border-radius: 50%;
    border: 2px solid #f8fafc;
    overflow: hidden;
    padding: 0;
    cursor: pointer;
    background: #1e293b;
    flex-shrink: 0;
  }
  .avatar-upload-circle img,
  .avatar-upload-circle span {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    color: white;
    font-size: 1rem;
  }

  .token-opts {
    display: flex;
    gap: 0.75rem;
    flex: 1;
    flex-wrap: wrap;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 0.76rem;
    color: #94a3b8;
  }

  .color-in {
    width: 56px;
    height: 32px;
    padding: 0;
    border: 1px solid #334155;
    border-radius: 6px;
    background: transparent;
    cursor: pointer;
  }

  .hidden-file {
    display: none;
  }

  input[type='text'],
  input[type='number'],
  select {
    background: #1e293b;
    border: 1px solid #334155;
    color: #f8fafc;
    padding: 0.36rem 0.55rem;
    border-radius: 6px;
    font-size: 0.82rem;
    width: 100%;
  }

  .creator-footer {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.75rem 1rem;
    background: #0b1120;
    border-top: 1px solid #1e293b;
  }

  .live-summary {
    font-size: 0.8rem;
    color: #cbd5e1;
  }

  .btn-nav {
    background: #1e293b;
    color: #f8fafc;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.42rem 0.9rem;
    font-size: 0.82rem;
    font-weight: 600;
    cursor: pointer;
  }
  .btn-nav:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
  .btn-nav.primary {
    background: #2563eb;
    border-color: #3b82f6;
  }
  .btn-nav.finish {
    background: #16a34a;
    border-color: #22c55e;
  }
  .feat-picker {
    margin-top: 0.65rem;
    padding: 0.6rem;
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 8px;
  }
  .feat-title {
    font-size: 0.74rem;
    color: #94a3b8;
    margin-bottom: 0.45rem;
  }
  .feat-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }
  .feat-chip {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.28rem 0.55rem;
    font-size: 0.75rem;
    color: #e2e8f0;
    cursor: pointer;
  }
  .mode-switch {
    display: inline-flex;
    gap: 0.35rem;
    margin-top: 0.25rem;
  }
  .mode-switch button {
    background: #0f172a;
    border: 1px solid #334155;
    color: #94a3b8;
    border-radius: 6px;
    padding: 0.22rem 0.55rem;
    font-size: 0.75rem;
    cursor: pointer;
  }
  .mode-switch button.active {
    background: #1d4ed8;
    border-color: #3b82f6;
    color: #ffffff;
    font-weight: 600;
  }
  .uni-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0.65rem;
    margin-bottom: 0.9rem;
  }
  .uni-grid .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 0.78rem;
    color: #cbd5e1;
  }
  .uni-grid input,
  .uni-act-add input,
  .uni-sec textarea {
    background: #020617;
    border: 1px solid #334155;
    border-radius: 6px;
    color: #f8fafc;
    padding: 0.38rem 0.55rem;
    font-size: 0.82rem;
  }
  .uni-sec {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
    margin-bottom: 0.85rem;
    font-size: 0.82rem;
  }
  .uni-acts-list {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  .uni-act-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: #0f172a;
    border: 1px solid #1e293b;
    border-radius: 6px;
    padding: 0.35rem 0.55rem;
  }
  .uni-act-add {
    display: grid;
    grid-template-columns: 1.5fr 70px 1fr auto;
    gap: 0.4rem;
  }
  .uni-notes-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
</style>
