// Every name and line the player reads about triggers and abilities. Whom a side reaches is in engine.js (`io`), word for word.
// In a line, {} is whom it touches.
module.exports={
triggers:{
 start:['Battle Start','Once, as the fight begins'],
 strike:['Strike','When I attack from the front'],
 dealt:['Damage Dealt','When another ally hurts an enemy'],
 taken:['Damage Taken','When I lose HP and survive'],
 asummon:['Ally Summon','When another unit brings one in'],
 esummon:['Enemy Summon','When a new enemy appears'],
 adeath:['Ally Death','When one of ours falls'],
 edeath:['Enemy Death','When one of theirs falls'],
 ashield:['Ally Gains Shield','When another unit protects us'],
 ahp:['Ally Gains HP','When another unit heals us'],
 apower:['Ally Gains Power','When another unit makes us stronger'],
 eshield:['Enemy Gains Shield','When one of theirs is protected'],
},
abilities:{
 shot:['Magic Missile','Hits {}'],
 ricochet:['Ricochet','Hits {} for 1, many times'],
 split:['Split Shot','Hits {} and one more, half each'],
 plague:['Plague','Hurts {} every turn'],
 bomb:['Bomb','When {} dies, its team is hit'],
 expose:['Expose','The next hit on {} is doubled'],
 bone:['Bone Cannon','Gives up an ally to hit an enemy'],
 treant:['Summon Treant','Grows a new ally'],
 reanimate:['Reanimate','Brings back a fallen ally'],
 shield:['Shield','Blocks damage to {}'],
 heal:['Heal','Gives {} back lost HP'],
 vitality:['Vitality','Raises max HP of {}'],
 strength:['Strength','More power for {}'],
},
// Said about places and sides.
ui:{blocked:'no room',anywhere:'the same on every side'},
};
