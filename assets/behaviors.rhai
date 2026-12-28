// Each function runs once per active tick for every part using it.
// Emission arguments are material, count, local x/y offset and x/y velocity.

fn pump() {
    if this.age < 300 && this.age % 2 == 0 {
        this.emit("Water", 10, 0, 9, 0, 40);
    }
}

fn flood_gate() {
    if this.state == 0 && this.near("Water") {
        this.state = 1;
        this.timer = 45;
    }
    if this.state == 1 && this.timer == 0 && this.linked {
        this.release();
        this.state = 2;
    }
}

fn fountain() {
    if this.age < 480 && this.age % 3 == 0 {
        let direction = if this.age % 120 < 60 { 1 } else { -1 };
        this.emit("Glow", 5, -6, -10, direction * 22, -108);
        this.emit("Float", 4, 6, -10, -direction * 26, -18);
    }
}

fn impact_flare() {
    if this.impact >= 24 && this.timer == 0 {
        this.timer = 100;
    }
    if this.timer > 0 && this.timer % 3 == 0 {
        this.emit("Fire", 7, -19, -4, -14, -48);
        this.emit("Fire", 7, 19, -4, 14, -48);
    }
}

fn kick_fuse() {
    if this.kicked && this.state == 0 {
        this.state = 1;
        this.timer = 90;
    }
    if this.state == 1 {
        if this.timer == 0 {
            this.remove();
            this.blast(14);
        } else if this.timer % 4 == 0 {
            this.emit("Glow", 4, 0, -8, 0, -44);
        }
    }
}
