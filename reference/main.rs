//! =============================================================================
//! 2D SPACE SHOOTER — Bevy 0.20
//! =============================================================================
//!
//! Bu dosya **tek günde bitirilebilir**, senin seviyene uygun, oynanabilir
//! bir sürüm. Her şey tek dosyada, numaralandırılmış bölümlerde.
//!
//! Kontroller:  WASD / Yön tuşları = hareket    Space = ateş    R = yeniden başla
//!
//! Bu dosya büyüdükçe (ilerleyen oturumlarda) modüllere bölmek doğal bir
//! adım olacak — ama şu an tek dosya, takip etmesi kolay.
//!
//! Bölümler:
//!   1) AYARLAR        — değiştireceğin tüm sayılar
//!   2) COMPONENT'LER  — özel component'ler (oyunun veri modeli)
//!   3) RESOURCE'LER   — global sayaç / durum
//!   4) SAHNE          — kamera, arka plan, oyuncu, HUD (bir kere çalışır)
//!   5) SİSTEMLER      — her kare çalışan oyun mantığı
//!   6) main()         — her şeyi bağla
//!
//! Doc: docs/DAY1.md (bugünün planı) · docs/ROADMAP.md · docs/ASSETS.md
//! =============================================================================

use bevy::prelude::*;
use bevy::text::{FontSize, FontSource};
use bevy::window::WindowResolution;
use rand::Rng;

// =============================================================================
// 1) AYARLAR
// =============================================================================
// Buradaki sayıları değiştirerek oyunun hissini anında değiştirebilirsin.
// (Bevy'de bunları `Resource` içinde de tutabilirsin; şimdilik `const` daha sade.)

const ARENA_W: f32 = 1280.0; // oynanabilir alan genişliği (piksel)
const ARENA_H: f32 = 720.0; // oynanabilir alan yüksekliği (piksel)

const PLAYER_SPEED: f32 = 420.0; // oyuncu hızı (piksel/saniye)
const PLAYER_RADIUS: f32 = 20.0; // çarpışma yarıçapı
const PLAYER_MAX_HP: u32 = 3; // can
const PLAYER_SIZE: Vec2 = Vec2::new(64.0, 48.0); // gemi ekranda kaç piksel

const BULLET_SPEED: f32 = 700.0; // mermi hızı
const BULLET_RADIUS: f32 = 8.0;
const BULLET_SIZE: Vec2 = Vec2::new(8.0, 48.0);
const FIRE_COOLDOWN: f32 = 0.18; // iki atış arası minimum süre (saniye)

const ENEMY_SPEED: f32 = 95.0; // düşman hızı
const ENEMY_RADIUS: f32 = 22.0;
const ENEMY_SIZE: Vec2 = Vec2::new(56.0, 50.0);
const ENEMY_SPAWN_INTERVAL: f32 = 1.0; // kaç saniyede bir düşman doğar

const SCORE_PER_ENEMY: u32 = 10; // bir düşman vurulunca kaç puan

// =============================================================================
// 2) COMPONENT'LER
// =============================================================================
// Component = bir varlığa takılan küçük veri parçası.
// "Marker" component veri taşımaz, sadece "bu ne?" sorusuna cevap verir
// (sistemler `With<Player>` ile bunları filtreler).
// "Veri" component'leri ise sistemin çalışma verisidir.

/// Oyuncu gemisi. (marker)
#[derive(Component)]
struct Player;

/// Oyuncu ateşlediğinde doğan mermi. (marker)
#[derive(Component)]
struct Bullet;

/// Düşman gemisi. (marker)
#[derive(Component)]
struct Enemy;

/// HUD yazılarının türü. (enum component — tek sorguda üç yazıyı da yönetiyoruz)
#[derive(Component, Clone, Copy)]
enum HudKind {
    Score,
    Hint,
    GameOver,
}

/// Hız vektörü (piksel/saniye).
///
/// ÖNEMLİ: Konum (`Transform`) ile hız (`Velocity`) ayrıdır. Konumu elle
/// değiştirmek yerine hızı değiştirip her karede `konum += hız * dt` yapıyoruz.
/// Böylece sonradan hızlanma/yavaşlama eklemek çok kolay olur.
#[derive(Component, Default)]
struct Velocity(Vec2);

/// Çarpışma yarıçapı (daire çarpışması için).
#[derive(Component)]
struct Radius(f32);

/// Can sayısı.
#[derive(Component)]
struct Health(u32);

/// Kalan ateş bekleme süresi (saniye). 0.0 ise ateşe hazır.
#[derive(Component)]
struct FireCooldown(f32);

// =============================================================================
// 3) RESOURCE'LER
// =============================================================================
// Resource = dünya çapında, tekil veri. `Res<T>` okur, `ResMut<T>` değiştirir.

/// Toplam puan.
#[derive(Resource, Default)]
struct Score(u32);

/// Oyunun durumu.
#[derive(Resource, Default)]
struct GameState {
    /// Oyun bitti mi? `true` ise hareket/ateş durur.
    game_over: bool,
}

/// Düşman doğurucu (periyodik sayaç).
#[derive(Resource)]
struct EnemySpawner {
    timer: Timer,
}

// =============================================================================
// 4) SAHNE — bir kere çalışan kurulum (Startup)
// =============================================================================

fn setup_scene(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut state: ResMut<GameState>,
) {
    state.game_over = false;
    commands.insert_resource(EnemySpawner {
        timer: Timer::from_seconds(ENEMY_SPAWN_INTERVAL, TimerMode::Repeating),
    });

    // --- Kamera ---
    // `Camera2d` component'i kendi `Camera`'sını otomatik ekler.
    commands.spawn(Camera2d);

    // --- Arka plan ---
    // Kenney'nin 256x256 arka planını ekranın tamamını kaplayacak şekilde esnetiyoruz.
    let mut background = Sprite::from_image(asset_server.load("kenney/bg_dark_purple.png"));
    background.custom_size = Some(Vec2::new(ARENA_W, ARENA_H));
    // Z = -100: en arkada kalsın, diğer her şey bunun üstünde çizilsin.
    commands.spawn((
        background,
        Transform::from_translation(Vec3::new(0.0, 0.0, -100.0)),
    ));

    // --- Oyuncu ---
    // Kenney gemi 99x75 piksel; ekranda 64x48 gösteriyoruz (oran korunuyor).
    let mut player = Sprite::from_image(asset_server.load("kenney/player_ship_blue.png"));
    player.custom_size = Some(PLAYER_SIZE);

    commands.spawn((
        Player,
        Velocity::default(),
        Radius(PLAYER_RADIUS),
        Health(PLAYER_MAX_HP),
        FireCooldown(0.0),
        player,
        Transform::from_translation(player_start()),
    ));

    // --- HUD ---
    spawn_hud(&mut commands, &asset_server);
}

/// Oyuncu başlangıç (ve yeniden doğma) konumu: ekranın alt ortası.
fn player_start() -> Vec3 {
    Vec3::new(0.0, -ARENA_H / 2.0 + 60.0, 10.0)
}

fn spawn_hud(commands: &mut Commands, asset_server: &AssetServer) {
    // Kenney fontu (assets/kenney/kenvector_future.ttf). Font yoksa HUD boş kalır.
    let font = FontSource::Handle(asset_server.load::<Font>("kenney/kenvector_future.ttf"));

    // --- Skor (sol üst) ---
    commands.spawn((
        HudKind::Score,
        Text::new("Skor: 0"),
        TextFont {
            font: font.clone(),
            font_size: FontSize::Px(28.0),
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            left: Val::Px(16.0),
            ..default()
        },
    ));

    // --- İpucu (sol alt) ---
    commands.spawn((
        HudKind::Hint,
        Text::new("WASD / Yon tuslari: hareket  |  Space: ates  |  R: yeniden basla"),
        TextFont {
            font: font.clone(),
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::srgb(0.75, 0.8, 0.95)),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(12.0),
            left: Val::Px(16.0),
            ..default()
        },
    ));

    // --- Game over (ekran ortası) ---
    commands.spawn((
        HudKind::GameOver,
        Text::new(""),
        TextFont {
            font,
            font_size: FontSize::Px(46.0),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.35, 0.35)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(40.0),
            left: Val::Px(50.0),
            ..default()
        },
    ));
}

// =============================================================================
// 5) SİSTEMLER — her kare çalışan oyun mantığı
// =============================================================================

/// 5.1 Oyuncu hareketi (sürekli, hıza dayalı).
///
/// `pressed` = basılı tutulduğu sürece (sürekli hareket için).
/// `just_pressed` = sadece basıldığı an (bir kez tetiklenen işler için).
pub fn move_player(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    state: Res<GameState>,
    mut players: Query<(&mut Transform, &mut Velocity), With<Player>>,
) {
    if state.game_over {
        return;
    }

    // (a) Girdi -> yön vektörü
    let mut direction = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        direction.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        direction.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        direction.x += 1.0;
    }
    // normalize_or_zero: çapraz giderken hızın artmasını engeller.
    let direction = direction.normalize_or_zero();

    let dt = time.delta_secs(); // kare süresi (saniye)
    let (half_w, half_h) = (ARENA_W / 2.0, ARENA_H / 2.0);

    for (mut transform, mut velocity) in &mut players {
        // (b) Hızı güncelle
        velocity.0 = direction * PLAYER_SPEED;

        // (c) Konumu hıza göre kaydır
        transform.translation.x += velocity.0.x * dt;
        transform.translation.y += velocity.0.y * dt;

        // (d) Alan sınırlarına sabitle (kenar boşluğu bırakıyoruz)
        transform.translation.x = transform.translation.x.clamp(-half_w + 40.0, half_w - 40.0);
        transform.translation.y = transform.translation.y.clamp(-half_h + 40.0, half_h - 40.0);
    }
}

/// 5.2 Ateş etme (cooldown'lu).
pub fn fire_bullets(
    mut commands: Commands,
    time: Res<Time>,
    asset_server: Res<AssetServer>,
    state: Res<GameState>,
    mut players: Query<(&Transform, &mut FireCooldown), With<Player>>,
) {
    if state.game_over {
        return;
    }

    let dt = time.delta_secs();

    for (transform, mut cooldown) in &mut players {
        cooldown.0 -= dt;
        if cooldown.0 > 0.0 {
            continue; // hâlâ bekliyor
        }
        cooldown.0 = FIRE_COOLDOWN; // sıfırla, sonraki atışa hazır ol

        let mut bullet = Sprite::from_image(asset_server.load("kenney/laser_blue.png"));
        bullet.custom_size = Some(BULLET_SIZE);

        commands.spawn((
            Bullet,
            Velocity(Vec2::new(0.0, BULLET_SPEED)),
            Radius(BULLET_RADIUS),
            bullet,
            // Geminin biraz üstünden çıksın.
            Transform::from_translation(transform.translation + Vec3::new(0.0, 28.0, 5.0)),
        ));
    }
}

/// 5.3 Mermi hareketi + ekrandan çıkınca yok olma.
pub fn move_bullets(
    mut commands: Commands,
    time: Res<Time>,
    state: Res<GameState>,
    mut bullets: Query<(Entity, &mut Transform, &Velocity), With<Bullet>>,
) {
    if state.game_over {
        return;
    }

    let dt = time.delta_secs();
    let top = ARENA_H / 2.0 + 60.0;

    for (entity, mut transform, velocity) in &mut bullets {
        transform.translation.x += velocity.0.x * dt;
        transform.translation.y += velocity.0.y * dt;

        if transform.translation.y > top {
            // try_despawn: varlık zaten yoksa sessizce geçer (panik yapmaz).
            commands.entity(entity).try_despawn();
        }
    }
}

/// 5.4 Düşman doğurma (periyodik) + hareketi.
pub fn spawn_enemies(
    mut commands: Commands,
    time: Res<Time>,
    asset_server: Res<AssetServer>,
    state: Res<GameState>,
    mut spawner: ResMut<EnemySpawner>,
) {
    if state.game_over {
        return;
    }

    spawner.timer.tick(time.delta());
    if !spawner.timer.just_finished() {
        return;
    }

    // Arena içinde rastgele bir X.
    let mut rng = rand::rng();
    let half_w = ARENA_W / 2.0 - 60.0;
    let x = rng.random_range(-half_w..half_w);

    let mut enemy = Sprite::from_image(asset_server.load("kenney/enemy_blue1.png"));
    enemy.custom_size = Some(ENEMY_SIZE);

    commands.spawn((
        Enemy,
        Velocity(Vec2::new(0.0, -ENEMY_SPEED)),
        Radius(ENEMY_RADIUS),
        enemy,
        Transform::from_translation(Vec3::new(x, ARENA_H / 2.0 + 40.0, 2.0)),
    ));
}

/// 5.5 Düşman hareketi + ekranın altından çıkınca yok olma.
pub fn move_enemies(
    mut commands: Commands,
    time: Res<Time>,
    state: Res<GameState>,
    mut enemies: Query<(Entity, &mut Transform, &Velocity), With<Enemy>>,
) {
    if state.game_over {
        return;
    }

    let dt = time.delta_secs();
    let bottom = -ARENA_H / 2.0 - 60.0;

    for (entity, mut transform, velocity) in &mut enemies {
        transform.translation.x += velocity.0.x * dt;
        transform.translation.y += velocity.0.y * dt;

        if transform.translation.y < bottom {
            commands.entity(entity).try_despawn();
        }
    }
}

/// 5.6 ÇARPIŞMA — iki tip çarpışma, tek sistem.
///
/// Bevy'de hazır fizik motoru yok; daire-daire çarpışmayı elle hesaplıyoruz:
///     mesafe <= yarıçap1 + yarıçap2  ->  çarpışma var
///
/// DİKKAT (Bevy B0001): Aynı sistemde bir query `&mut Transform` alıyorsa,
/// diğer query `&Transform` ALAMAZ (panik olur). Düşman query'sine
/// `Without<Player>` yazarak "ikisi kesin çakışmaz" diyoruz.
///
/// DİKKAT 2: Aynı varlığı iki kez yok etmek panik yaratır. Bu yüzden
/// "ölü" varlıkları tek listede toplayıp sonra birer kez yok ediyoruz.
pub fn handle_collisions(
    mut commands: Commands,
    mut score: ResMut<Score>,
    mut state: ResMut<GameState>,
    bullets: Query<(Entity, &Transform, &Radius), (With<Bullet>, Without<Player>)>,
    enemies: Query<(Entity, &Transform, &Radius), (With<Enemy>, Without<Player>)>,
    mut players: Query<(&mut Health, &mut Transform), With<Player>>,
) {
    if state.game_over {
        return;
    }

    let mut dead: Vec<Entity> = Vec::new(); // silinecek varlıklar
    let mut gained = 0; // kazanılan puan

    // --- (a) Mermi -> düşman ---
    for (bullet_entity, bullet_transform, bullet_radius) in &bullets {
        for (enemy_entity, enemy_transform, enemy_radius) in &enemies {
            if dead.contains(&enemy_entity) {
                continue; // bu düşman zaten öldü
            }
            let hit = bullet_transform.translation.distance(enemy_transform.translation)
                <= bullet_radius.0 + enemy_radius.0;
            if hit {
                dead.push(bullet_entity);
                dead.push(enemy_entity);
                gained += 1;
                break; // bir mermi tek düşmana hasar verir
            }
        }
    }

    // --- (b) Düşman -> oyuncu ---
    let mut damaged_player = false;
    for (enemy_entity, enemy_transform, enemy_radius) in &enemies {
        if dead.contains(&enemy_entity) {
            continue;
        }
        for (mut health, mut transform) in &mut players {
            let hit = enemy_transform.translation.distance(transform.translation)
                <= enemy_radius.0 + PLAYER_RADIUS;
            if hit {
                damaged_player = true;
                dead.push(enemy_entity);
                // Canı kalan oyuncu başlangıca döner.
                transform.translation = player_start();
                break;
            }
        }
        if damaged_player {
            break;
        }
    }

    // --- (c) Sonuçları uygula ---
    score.0 += gained * SCORE_PER_ENEMY;

    if damaged_player {
        for (mut health, _) in &mut players {
            health.0 = health.0.saturating_sub(1);
            if health.0 == 0 {
                state.game_over = true;
            }
        }
    }

    for entity in dead {
        commands.entity(entity).try_despawn();
    }
}

/// 5.7 HUD güncelleme (sadece veri değişince yaz).
///
/// `is_changed()` = bu resource değişti mi? Değişmediyse hiçbir şey yapma.
pub fn update_hud(
    score: Res<Score>,
    state: Res<GameState>,
    mut hud: Query<(&HudKind, &mut Text)>,
) {
    for (kind, mut text) in &mut hud {
        match kind {
            HudKind::Score => {
                if score.is_changed() {
                    text.0 = format!("Skor: {}", score.0);
                }
            }
            HudKind::GameOver => {
                if state.is_changed() {
                    text.0 = if state.game_over {
                        "GAME OVER\nR tusuna bas".to_string()
                    } else {
                        String::new()
                    };
                }
            }
            HudKind::Hint => {} // ipucu hep aynı
        }
    }
}

/// 5.8 Yeniden başlatma (game over olduktan sonra `R`).
pub fn restart_game(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<GameState>,
    mut score: ResMut<Score>,
    bullets: Query<Entity, With<Bullet>>,
    enemies: Query<Entity, With<Enemy>>,
    mut players: Query<(&mut Health, &mut Transform, &mut FireCooldown), With<Player>>,
) {
    if !state.game_over {
        return;
    }
    if !keys.just_pressed(KeyCode::KeyR) {
        return;
    }

    // Sahnedeki mermi ve düşmanları temizle.
    for entity in &bullets {
        commands.entity(entity).try_despawn();
    }
    for entity in &enemies {
        commands.entity(entity).try_despawn();
    }

    // Skoru ve durumu sıfırla.
    score.0 = 0;
    state.game_over = false;

    // Oyuncuyu eski haline getir.
    for (mut health, mut transform, mut cooldown) in &mut players {
        health.0 = PLAYER_MAX_HP;
        transform.translation = player_start();
        cooldown.0 = 0.0;
    }
}

// =============================================================================
// 6) main() — her şeyi bağla
// =============================================================================

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Space Shooter".into(),
                    resolution: WindowResolution::new(ARENA_W as u32, ARENA_H as u32).with_scale_factor_override(1.0),
                    resizable: false,
                    ..default()
                }),
                ..default()
            }),
        )
        // Global durum
        .insert_resource(Score::default())
        .insert_resource(GameState::default())
        // Bir kere çalışan kurulum
        .add_systems(Startup, setup_scene)
        // Her kare çalışan oyun döngüsü
        // `.chain()` = sistemler verilen sırada çalışsın (birinin bitmesini bekle).
        .add_systems(
            Update,
            (
                move_player,
                fire_bullets,
                move_bullets,
                spawn_enemies,
                move_enemies,
                handle_collisions,
                update_hud,
                restart_game,
            )
                .chain(),
        )
        .run();
}
