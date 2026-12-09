
atomic_int128_operations.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x220
               	mov	x0, #0x1                // =1
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	mov	x2, sp
               	stp	xzr, xzr, [sp]
               	mov	x3, #0x5                // =5
               	add	x4, sp, #0xd0
               	stp	x3, x0, [sp, #0xd0]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x2
               	mov	x15, x4
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x3, x16
               	cbz	w3, <addr>
               	ldp	x3, x4, [sp]
               	orr	x3, x3, x4
               	cbz	x3, <addr>
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, #0x3                // =3
               	stp	x3, xzr, [sp]
               	mov	x3, #0x9                // =9
               	add	x4, sp, #0xe0
               	stp	x3, xzr, [sp, #0xe0]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x2
               	mov	x15, x4
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x2, x16
               	cbnz	x2, <addr>
               	ldp	x2, x3, [sp]
               	mov	x17, #0x5               // =5
               	eor	x2, x2, x17
               	eor	x3, x3, #0x1
               	orr	x2, x2, x3
               	cbz	x2, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldp	x2, x4, [x1]
               	add	x3, sp, #0xf0
               	stp	x2, x4, [sp, #0xf0]
               	add	x4, sp, #0x30
               	ldp	x2, x5, [sp, #0xf0]
               	cmp	x2, #0x6
               	cset	x6, lo
               	sub	x2, x2, #0x6
               	sub	x5, x5, x6
               	stp	x2, x5, [sp, #0x30]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x3
               	mov	x15, x4
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x2, x16
               	cbz	x2, <addr>
               	ldp	x2, x3, [sp, #0xf0]
               	mov	x17, #0x5               // =5
               	eor	x2, x2, x17
               	eor	x3, x3, #0x1
               	orr	x2, x2, x3
               	cbnz	x2, <addr>
               	add	x2, sp, #0x100
               	stp	xzr, xzr, [sp, #0x100]
               	add	x3, sp, #0x110
               	stp	xzr, xzr, [sp, #0x110]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x2
               	mov	x15, x3
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspa	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	ldp	x2, x3, [sp, #0x100]
               	mvn	x2, x2
               	orr	x2, x2, x3
               	cbz	x2, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldp	x2, x3, [x1]
               	add	x4, sp, #0x120
               	stp	x2, x3, [sp, #0x120]
               	add	x5, sp, #0x40
               	ldp	x2, x6, [sp, #0x120]
               	add	x3, x2, #0x1
               	cmp	x3, x2
               	cset	x2, lo
               	add	x2, x6, x2
               	stp	x3, x2, [sp, #0x40]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x4
               	mov	x15, x5
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	casp	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x2, x16
               	cbz	x2, <addr>
               	ldp	x2, x3, [sp, #0x40]
               	eor	x3, x3, x0
               	orr	x2, x2, x3
               	cbz	x2, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x3, x2, [x2]
               	ldp	x5, x6, [x1]
               	add	x4, sp, #0x130
               	stp	x5, x6, [sp, #0x130]
               	add	x5, sp, #0x50
               	stp	x3, x2, [sp, #0x50]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x4
               	mov	x15, x5
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x6, x16
               	cbz	x6, <addr>
               	ldp	x2, x3, [sp, #0x130]
               	eor	x3, x3, x0
               	orr	x2, x2, x3
               	cbnz	x2, <addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x3, x4, [x2]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x5, x2, [x2]
               	eor	x3, x3, x5
               	eor	x2, x4, x2
               	orr	x2, x3, x2
               	cbz	x2, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldp	x3, x4, [x1]
               	add	x2, sp, #0x140
               	stp	x3, x4, [sp, #0x140]
               	add	x3, sp, #0x60
               	ldp	x4, x5, [sp, #0x140]
               	and	x4, x4, #0x7
               	and	x5, x5, x0
               	stp	x4, x5, [sp, #0x60]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x2
               	mov	x15, x3
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x4, x16
               	cbz	x4, <addr>
               	ldp	x2, x3, [sp, #0x140]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x4, x0, [x0]
               	eor	x2, x2, x4
               	eor	x0, x3, x0
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x2, x0, [x0]
               	mov	x17, #0x5               // =5
               	eor	x2, x2, x17
               	orr	x0, x2, x0
               	cbz	x0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldp	x2, x3, [x1]
               	add	x0, sp, #0x150
               	stp	x2, x3, [sp, #0x150]
               	add	x2, sp, #0x70
               	ldp	x3, x4, [sp, #0x150]
               	orr	x4, x4, #0x1800000000
               	stp	x3, x4, [sp, #0x70]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x0
               	mov	x15, x2
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x3, x16
               	cbz	x3, <addr>
               	ldp	x0, x2, [sp, #0x70]
               	mov	x17, #0x5               // =5
               	eor	x0, x0, x17
               	eor	x2, x2, #0x1800000000
               	orr	x0, x0, x2
               	cbz	x0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldp	x2, x3, [x1]
               	add	x0, sp, #0x160
               	stp	x2, x3, [sp, #0x160]
               	add	x2, sp, #0x80
               	ldp	x3, x4, [sp, #0x160]
               	eor	x4, x4, #0x800000000
               	stp	x3, x4, [sp, #0x80]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x0
               	mov	x15, x2
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x3, x16
               	cbz	x3, <addr>
               	ldp	x0, x2, [sp, #0x80]
               	mov	x17, #0x5               // =5
               	eor	x0, x0, x17
               	eor	x2, x2, #0x1000000000
               	orr	x0, x0, x2
               	cbz	x0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2a               // =42
               	ldp	x3, x4, [x1]
               	add	x2, sp, #0x170
               	stp	x3, x4, [sp, #0x170]
               	add	x3, sp, #0x90
               	stp	x0, xzr, [sp, #0x90]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x2
               	mov	x15, x3
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspl	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x4, x16
               	cbz	x4, <addr>
               	mov	x0, #0x2a               // =42
               	add	x2, sp, #0x180
               	stp	x0, xzr, [sp, #0x180]
               	mov	x3, #0x2b               // =43
               	add	x4, sp, #0x190
               	stp	x3, xzr, [sp, #0x190]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x2
               	mov	x15, x4
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	ldp	x2, x3, [sp, #0x180]
               	eor	x0, x2, x0
               	orr	x0, x0, x3
               	cbnz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	x2, sp, #0x1a0
               	stp	x0, xzr, [sp, #0x1a0]
               	mov	x0, #0x2                // =2
               	add	x3, sp, #0x1b0
               	stp	x0, xzr, [sp, #0x1b0]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x2
               	mov	x15, x3
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x0, x16
               	cbnz	w0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x2, x0, [x0]
               	mov	x17, #0x2b              // =43
               	eor	x2, x2, x17
               	orr	x0, x2, x0
               	cbz	x0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1               // =-1
               	ldp	x3, x4, [x1]
               	add	x2, sp, #0x1c0
               	stp	x3, x4, [sp, #0x1c0]
               	add	x3, sp, #0xa0
               	stp	x0, x0, [sp, #0xa0]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x2
               	mov	x15, x3
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x4, x16
               	cbz	x4, <addr>
               	add	x0, sp, #0x10
               	stp	xzr, xzr, [sp, #0x10]
               	add	x2, sp, #0x1d0
               	stp	xzr, xzr, [sp, #0x1d0]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x0
               	mov	x15, x2
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	ldp	x0, x2, [sp, #0x10]
               	mvn	x0, x0
               	mvn	x2, x2
               	orr	x0, x0, x2
               	cbnz	x0, <addr>
               	ldp	x0, x2, [x1]
               	add	x3, sp, #0x1e0
               	stp	x0, x2, [sp, #0x1e0]
               	add	x4, sp, #0xb0
               	ldp	x0, x5, [sp, #0x1e0]
               	add	x2, x0, #0x1
               	cmp	x2, x0
               	cset	x0, lo
               	add	x0, x5, x0
               	stp	x2, x0, [sp, #0xb0]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x3
               	mov	x15, x4
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x0, x16
               	cbz	x0, <addr>
               	ldp	x0, x2, [sp, #0x1e0]
               	mvn	x0, x0
               	mvn	x2, x2
               	orr	x0, x0, x2
               	cbnz	x0, <addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x0, x3, [x2]
               	orr	x0, x0, x3
               	cbz	x0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x3, sp, #0x20
               	stp	xzr, xzr, [sp, #0x20]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x4, x5, [x0]
               	add	x6, sp, #0x1f0
               	stp	x4, x5, [sp, #0x1f0]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x3
               	mov	x15, x6
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x6, x16
               	cbz	w6, <addr>
               	ldp	x6, x2, [x2]
               	ldp	x7, x8, [x0]
               	eor	x6, x6, x7
               	eor	x2, x2, x8
               	orr	x2, x6, x2
               	cbz	x2, <addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x2, sp, #0x200
               	stp	x4, x5, [x29, #-0x20]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x3
               	mov	x15, x2
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspa	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x2, x16
               	cbnz	x2, <addr>
               	ldp	x2, x3, [sp, #0x20]
               	ldp	x4, x0, [x0]
               	eor	x2, x2, x4
               	eor	x0, x3, x0
               	orr	x0, x2, x0
               	cbz	x0, <addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x3, x4, [x1]
               	add	x2, sp, #0x210
               	stp	x3, x4, [x29, #-0x10]
               	add	x3, sp, #0xc0
               	stp	x0, x0, [sp, #0xc0]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x2
               	mov	x15, x3
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x4, x16
               	cbz	x4, <addr>
               	ldp	x1, x2, [x29, #-0x10]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x3, x0, [x0]
               	eor	x1, x1, x3
               	eor	x0, x2, x0
               	orr	x0, x1, x0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x1, x0, [x0]
               	eor	x1, x1, #0x1
               	eor	x0, x0, #0x1
               	orr	x0, x1, x0
               	cbz	x0, <addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
