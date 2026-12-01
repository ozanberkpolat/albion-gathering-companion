//! Albion message codes this app uses. They move when SBI patches the game.
//! Source: AFMDataClientCore `EventCodes.cs` / `OperationCodes.cs` (position = value),
//! https://github.com/JPCodeCraft/AFMDataClientCore. Check them there after every game patch.

/// Operation (request/response code in param 253).
pub const OP_JOIN: i64 = 2;
/// The client's own walking (request): param 1 = current position [x, y].
pub const OP_MOVE: i64 = 22;
/// The market window's "My Orders" list: an answer per side, orders as JSON strings, in clear.
pub const OP_MY_ORDERS: i64 = 94;
/// Place a sell order (request, in clear): 1 amount (1 seen for one item), 2 item object id, 3 price x 10000, 4 hours.
pub const OP_SELL_ORDER: i64 = 79;
/// The client's own harvest start (request): param 1 = node object id.
pub const OP_HARVEST_START: i64 = 52;
/// Harvestable nodes the client is told about (only ever shown for the node being harvested):
/// list 39: 0 ids, 1 types, 2 tiers, 4 charges (bytes or arrays); single 40: 0 id, 5 type,
/// 7 tier, 10 charges, 11 enchant; change 46: 0 id, 1 charges left, 2 enchant.
pub const EV_HARVESTABLE_LIST: i64 = 39;
pub const EV_HARVESTABLE: i64 = 40;
pub const EV_HARVESTABLE_CHANGE: i64 = 46;

/// Join response params: main inventory container guid (16 bytes) and its slot object ids.
pub const JOIN_BAG_CONTAINER: u8 = 54;
pub const JOIN_BAG_SLOTS: u8 = 55;
/// Join response param: own position [x, y].
pub const JOIN_POSITION: u8 = 9;

/// Events (code in param 252; Photon event code 3 is always Move).
pub const EV_MOVE: i64 = 3;
pub const EV_INVENTORY_PUT_ITEM: i64 = 26; // 0 object id, 2 container guid (16 bytes)
pub const EV_INVENTORY_DELETE_ITEM: i64 = 27; // 0 object id
pub const EV_NEW_SIMPLE_ITEM: i64 = 32; // 0 object id, 1 item index, 2 quantity
/// The other item announcements with the same first params (0 object id, 1 item index, 2
/// quantity): equipment (tools, gear) 30, furniture 33, journals 35, laborers 36, legendary-soul
/// equipment 37. Without them a bag of tools looked like an unreadable bag.
pub const EV_NEW_OTHER_ITEMS: [i64; 5] = [30, 33, 35, 36, 37];
pub const EV_HARVEST_FINISHED: i64 = 61;
/// CraftingFocusUpdate: 0 actor id, 2 change, 3 focus left (floats). Sent when focus changes
/// (AFM source; not yet seen in our own captures, 2026-11-28).
pub const EV_FOCUS_UPDATE: i64 = 10;
pub const FOCUS_LEFT: u8 = 3;
/// FullAchievementInfo (Destiny Board), on every map change: 2 = node indexes
/// (data/destiny.txt names them), 3 = their levels (bytes). A node at level 0 is only reachable
/// ("0/100" in the game): its tier opens at level 1 (owner's screenshot, 2026-11-28).
pub const EV_DESTINY: i64 = 150;
pub const DESTINY_UNLOCKED: u8 = 2;
pub const DESTINY_LEVELS: u8 = 3;
/// FullAchievementProgressInfo, with 150 on every map change: 1 = node indexes, 3 = share of
/// the current level done (floats), 4 = fame in it as "[[fame x 10000]]" strings (2026-11-26
/// capture: CRAFT_REFINE_FIBER_T4 0.691 and "[[25650000]]" = 2,565 of the 3,713 its level 0 needs).
pub const EV_DESTINY_PROGRESS: i64 = 153;
pub const EV_UPDATE_MONEY: i64 = 81;
pub const EV_UPDATE_FAME: i64 = 82;
/// UpdateFame param present only on kill fame (2026-11-27 PvE capture: 2 own kills, each
/// followed by NewSilverObject with param 3 = the mob's object id; gathering fame carries
/// params 12-14 instead).
pub const FAME_KILL: u8 = 3;
pub const EV_OTHER_GRABBED_LOOT: i64 = 278;

/// Join response param holding the silver balance (x10000). Not in AFM; found in the
/// 2026-11-26 capture: Join 807107353 + TakeSilver 959175 = next UpdateMoney 808066528.
pub const JOIN_SILVER: u8 = 33;

/// Join response param: premium expiry as .NET ticks (AFM JoinResponse reads it too).
pub const JOIN_PREMIUM_UNTIL: u8 = 90;

/// Fixed-point scale Albion uses for silver and fame.
pub const FIXED: f64 = 10_000.0;
