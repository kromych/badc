
math_classify_type_generic.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x16, #0x800000          // =8388608
               	fmov	s0, w16
               	mov	x16, #0x400000          // =4194304
               	fmov	s1, w16
               	str	s1, [sp, #0x10]
               	str	s0, [sp, #0x18]
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	str	s0, [sp, #0x20]
               	mov	x16, #0x80000000        // =2147483648
               	fmov	s1, w16
               	str	s1, [sp, #0x28]
               	mov	x16, #0x8000000000000   // =2251799813685248
               	fmov	d1, x16
               	str	d1, [sp, #0x30]
               	fmov	d1, #1.00000000
               	str	d1, [sp, #0x38]
               	ldr	d1, [sp, #0x38]
               	fmov	x0, d1
               	ubfx	x0, x0, #52, #11
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w0, #0x7ff
               	b.eq	<addr>
               	ldr	d1, [sp, #0x30]
               	fmov	x0, d1
               	ubfx	x0, x0, #52, #11
               	cbnz	w0, <addr>
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s1, w16
               	str	s1, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	ubfx	x0, x0, #23, #8
               	cbnz	w0, <addr>
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	ubfx	x0, x0, #23, #8
               	cbnz	w0, <addr>
               	fmov	s0, #1.00000000
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	ubfx	x0, x0, #23, #8
               	cbnz	w0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w0, #0xff
               	b.eq	<addr>
               	ldr	s0, [sp, #0x18]
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	ubfx	x0, x0, #23, #8
               	cbz	w0, <addr>
               	cmp	w0, #0xff
               	b.eq	<addr>
               	ldr	s0, [sp, #0x10]
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	ubfx	x0, x0, #23, #8
               	cbnz	w0, <addr>
               	ldr	s0, [sp, #0x10]
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	ubfx	x1, x0, #23, #8
               	and	x0, x0, #0x7fffff
               	cbnz	w1, <addr>
               	cmp	w0, #0x0
               	mov	x16, #0x3               // =3
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, ne
               	cmp	w0, #0x3
               	b.ne	<addr>
               	ldr	s0, [sp, #0x10]
               	fcvt	d0, s0
               	fmov	x0, d0
               	ubfx	x0, x0, #52, #11
               	cbnz	w0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w0, #0x7ff
               	b.eq	<addr>
               	ldr	d0, [sp, #0x30]
               	fmov	x0, d0
               	ubfx	x1, x0, #52, #11
               	and	x0, x0, #0xfffffffffffff
               	cbnz	w1, <addr>
               	cmp	x0, #0x0
               	mov	x16, #0x3               // =3
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, ne
               	cmp	w0, #0x3
               	b.ne	<addr>
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	ubfx	x1, x0, #23, #8
               	and	x0, x0, #0x7fffff
               	cbnz	w1, <addr>
               	cmp	w0, #0x0
               	mov	x16, #0x3               // =3
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, ne
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	ubfx	x1, x0, #23, #8
               	and	x0, x0, #0x7fffff
               	cbnz	w1, <addr>
               	cmp	w0, #0x0
               	mov	x16, #0x3               // =3
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, ne
               	cbnz	w0, <addr>
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	ubfx	x1, x0, #23, #8
               	and	x0, x0, #0x7fffff
               	cbnz	w1, <addr>
               	cmp	w0, #0x0
               	mov	x16, #0x3               // =3
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, ne
               	cmp	w0, #0x1
               	b.eq	<addr>
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	ubfx	x1, x0, #23, #8
               	and	x0, x0, #0x7fffff
               	cbnz	w1, <addr>
               	cmp	w0, #0x0
               	mov	x16, #0x3               // =3
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, ne
               	cbz	w0, <addr>
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldr	s0, [sp, #0x10]
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	ubfx	x1, x0, #23, #8
               	and	x0, x0, #0x7fffff
               	cbnz	w1, <addr>
               	cmp	w0, #0x0
               	mov	x16, #0x3               // =3
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, ne
               	cbz	w0, <addr>
               	cmp	w0, #0x1
               	b.ne	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	lsr	x0, x0, #31
               	cbz	w0, <addr>
               	ldr	s0, [sp, #0x18]
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	lsr	x0, x0, #31
               	cbnz	w0, <addr>
               	ldr	s0, [sp, #0x10]
               	fneg	s0, s0
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	lsr	x0, x0, #31
               	cbz	w0, <addr>
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	ubfx	x1, x0, #23, #8
               	and	x0, x0, #0x7fffff
               	cbnz	w1, <addr>
               	cmp	w0, #0x0
               	mov	x16, #0x3               // =3
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, ne
               	cbnz	w0, <addr>
               	ldr	s0, [sp, #0x20]
               	fmov	s1, #1.00000000
               	fcmp	s0, s1
               	b.vc	<addr>
               	ldr	d0, [sp, #0x38]
               	fmov	d1, #2.00000000
               	fcmp	d0, d1
               	b.vc	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w1, #0xff
               	b.ne	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, ne
               	b	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w1, #0xff
               	b.ne	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, ne
               	b	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	cmp	w1, #0xff
               	b.ne	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, ne
               	b	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	cmp	w1, #0xff
               	b.ne	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, ne
               	b	<addr>
               	cmp	w1, #0xff
               	b.ne	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, ne
               	b	<addr>
               	cmp	w1, #0xff
               	b.ne	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, ne
               	b	<addr>
               	cmp	w1, #0x7ff
               	b.ne	<addr>
               	cmp	x0, #0x0
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, ne
               	b	<addr>
               	cmp	w1, #0xff
               	b.ne	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, ne
               	b	<addr>
               	cmp	w0, #0xff
               	b.eq	<addr>
               	b	<addr>
               	cmp	w0, #0xff
               	b.eq	<addr>
               	b	<addr>
               	cmp	w0, #0xff
               	b.eq	<addr>
               	b	<addr>
               	cmp	w0, #0x7ff
               	b.eq	<addr>
               	b	<addr>
