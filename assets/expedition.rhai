// Creature decisions. The host enforces sight, cooldown, windup and collision.
fn seed_dance() {
    if this.visible {
        let toward = if this.dx > 0 { 1 } else { -1 };
        let climb = if this.age % 120 < 60 { -14 } else { 14 };
        if this.distance < 32 {
            this.steer(-28 * toward, climb);
        } else if this.distance < 56 {
            this.steer(0, climb);
        } else {
            this.steer(24 * toward, climb);
        }
        if this.ready { this.attack(); }
    }
}

fn ram_rush() {
    if this.visible && this.grounded {
        let toward = if this.dx > 0 { 1 } else { -1 };
        if this.ready {
            this.attack();
            this.state += 1;
            this.emit("Frost", 6, 0, -9, 0, -25);
        } else if this.distance < 18 {
            this.steer(-22 * toward, 0);
        } else if this.health < 40 && this.timer == 0 {
            this.steer(25 * toward, -38);
            this.timer = 48;
        }
    }
}

// Abilities. The timer is a cooldown in simulation ticks.
fn frost_jet() {
    this.jet("Frost", 14, 100);
    this.timer = 5;
}

fn ember_drill() {
    this.strike(7);
    this.jet("Fire", 20, 85);
    this.timer = 22;
}

fn vault() {
    let side = if this.dx > 0 { 82 } else { -82 };
    this.boost(side, -105);
    this.emit("Glow", 18, 0, 4, 0, 45);
    this.guard(32);
    this.timer = 60;
}

// World events. These functions run only while enabled.
fn snowfall() {
    if this.timer == 0 {
        let x = (this.age * 17 % 85) - 42;
        this.emit("Snow", 5, x, -32, -6, 9);
        this.timer = if this.region == "Rime" { 2 } else { 5 };
    }
}

fn cave_dust() {
    if this.region != "Pines" && this.blasts > 0 {
        this.timer = 24;
    }
    if this.timer > 0 && this.timer % 2 == 0 {
        let x = (this.timer * 7 % 41) - 20;
        this.emit("Sand", 11, x, -23, 0, 28);
    }
}

fn harvest() {
    if this.kills > 0 {
        this.heal(12);
        this.emit("Glow", 26, 0, -11, 0, -48);
        this.state += this.kills;
    }
}
