
long_double_math.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x0, #0x4000000000000000 // =4611686018427387904
               	mov	x7, sp
               	stp	xzr, x0, [sp]
               	mov	x0, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x0, [sp, #0x10]
               	mov	x0, #0x400000000000     // =70368744177664
               	movk	x0, #0xc000, lsl #48
               	stp	xzr, x0, [sp, #0x20]
               	add	x0, sp, #0x40
               	mov	x1, #0x4002000000000000 // =4612248968380809216
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	add	x7, sp, #0x50
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x10
               	ldr	q0, [x7]
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x4002000000000000 // =4612248968380809216
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	add	x0, sp, #0x40
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	add	x7, sp, #0x50
               	ldr	q0, [x7]
               	add	x0, sp, #0x78
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x3ffe, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	ldrsw	x0, [sp, #0x78]
               	cmp	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	add	x0, sp, #0x30
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #-0x4002000000000000 // =-4612248968380809216
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x30
               	add	x0, sp, #0x50
               	mov	x1, #-0x4000000000000000 // =-4611686018427387904
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	add	x0, sp, #0x50
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4002, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x4009000000000000 // =4614219293217783808
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0xc000, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #-0x4000000000000000 // =-4611686018427387904
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #-0x4000000000000000 // =-4611686018427387904
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0xc000, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	cmn	x0, #0x3
               	b.ne	<addr>
               	add	x7, sp, #0x10
               	ldr	q0, [x7]
               	bl	<addr>
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #-0x4000000000000000 // =-4611686018427387904
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	cmn	x0, #0x2
               	b.ne	<addr>
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	cmp	x0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x10
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	stp	xzr, xzr, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	add	x0, sp, #0x50
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x50
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x7, sp
               	add	x0, sp, #0x50
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x50
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x60
               	mov	x0, #0x800000000000     // =140737488355328
               	movk	x0, #0x4000, lsl #48
               	stp	xzr, x0, [sp, #0x60]
               	add	x0, sp, #0x50
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	add	x0, sp, #0x10
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x7, sp
               	add	x0, sp, #0x10
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	add	x0, sp, #0x40
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	add	x7, sp, #0x50
               	ldr	q0, [x7]
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x3
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	add	x0, sp, #0x40
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	add	x7, sp, #0x50
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x50
               	stp	xzr, xzr, [sp, #0x50]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x50
               	mov	x0, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x0, [sp, #0x50]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	stp	xzr, xzr, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x7, sp
               	add	x0, sp, #0x40
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	add	x7, sp, #0x50
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x50
               	mov	x0, #0x800000000000     // =140737488355328
               	movk	x0, #0x4000, lsl #48
               	stp	xzr, x0, [sp, #0x50]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x4002000000000000 // =4612248968380809216
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x50
               	mov	x0, #0x900000000000     // =158329674399744
               	movk	x0, #0x4005, lsl #48
               	stp	xzr, x0, [sp, #0x50]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x50
               	stp	xzr, xzr, [sp, #0x50]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	stp	xzr, xzr, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x50
               	stp	xzr, xzr, [sp, #0x50]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x60
               	stp	xzr, xzr, [sp, #0x60]
               	add	x0, sp, #0x50
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	stp	xzr, xzr, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	ldr	q0, [x7]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	add	x0, sp, #0x20
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #-0x4000000000000000 // =-4611686018427387904
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x7, sp
               	add	x0, sp, #0x10
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x3fff800000000000 // =4611545280939032576
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x10
               	ldr	q0, [x7]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x10
               	ldr	q0, [x7]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	add	x0, sp, #0x10
               	ldr	q0, [x7]
               	ldr	q1, [x7]
               	ldr	q2, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x200000000000     // =35184372088832
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7fff000000000000 // =9223090561878065152
               	stp	xzr, x0, [sp, #0x40]
               	adrp	x16, <page>
               	ldr	d0, [x16]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	add	x7, sp, #0x50
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cmp	w0, #0x0
               	b.le	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	blr	x0
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x18               // =24
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
