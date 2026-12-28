
gcc_nan_builtins_and_type_classes.aarch64:	file format elf64-littleaarch64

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

<bits32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x70
               	adrp	x0, <addr>
               	ldr	d0, [x0]
               	fmov	x0, d0
               	mov	x17, #0x7ff4000000000000 // =9219994337134247936
               	cmp	x0, x17
               	b.ne	<addr>
               	adrp	x0, <addr>
               	ldr	s0, [x0, #0x8]
               	bl	<addr>
               	mov	x17, #0x5               // =5
               	movk	x17, #0x7f80, lsl #16
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x16, #0x7fa00000        // =2141192192
               	fmov	s0, w16
               	bl	<addr>
               	mov	x17, #0x7fa00000        // =2141192192
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x44]
               	bl	<addr>
               	mov	x17, #0x3               // =3
               	movk	x17, #0x7fc0, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x400000000000     // =70368744177664
               	movk	x0, #0x7fff, lsl #48
               	add	x1, sp, #0x38
               	mov	x2, sp
               	stp	xzr, x0, [sp]
               	add	x0, sp, #0x60
               	stp	xzr, xzr, [x0]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x2, [sp, #0x38]
               	cbnz	x2, <addr>
               	ldr	x2, [sp, #0x40]
               	mov	x17, #0x400000000000    // =70368744177664
               	movk	x17, #0x7fff, lsl #48
               	cmp	x2, x17
               	b.ne	<addr>
               	mov	x2, #0x123              // =291
               	mov	x3, #0x7fff800000000000 // =9223231299366420480
               	mov	x4, sp
               	stp	x2, x3, [sp]
               	stp	xzr, xzr, [x0]
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x0, [sp, #0x38]
               	cmp	x0, #0x123
               	b.ne	<addr>
               	ldr	x0, [sp, #0x40]
               	mov	x17, #0x7fff800000000000 // =9223231299366420480
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, #0x1               // =1
               	str	x16, [sp, #0x20]
               	mov	x0, #0x100000001        // =4294967297
               	str	x0, [sp, #0x48]
               	mov	x0, #0x1                // =1
               	movk	x0, #0x8, lsl #32
               	str	x0, [sp, #0x50]
               	mov	x0, #0x5                // =5
               	movk	x0, #0x5, lsl #32
               	str	x0, [sp, #0x58]
               	mov	x0, #0xc                // =12
               	movk	x0, #0xd, lsl #32
               	str	x0, [sp, #0x60]
               	mov	x0, #0x13               // =19
               	movk	x0, #0x5, lsl #32
               	str	x0, [sp, #0x68]
               	add	x0, sp, #0x48
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x28               // =40
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0x28]
               	ldr	x1, [sp, #0x28]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldrsw	x0, [x0, x1, lsl #2]
               	str	x1, [sp, #0x18]
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	x1, [sp, #0x18]
               	cbnz	x0, <addr>
               	str	x1, [sp, #0x18]
               	bl	<addr>
               	ldr	x1, [sp, #0x18]
               	cbnz	w0, <addr>
               	ldr	x0, [sp, #0x20]
               	cmp	w0, w1
               	b.eq	<addr>
               	b	<addr>
               	mov	x17, #0xc00000          // =12582912
               	cmp	w0, w17
               	b.ne	<addr>
               	ldr	x0, [sp, #0x28]
               	b	<addr>
               	mov	x17, #0x400000          // =4194304
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	mov	x17, #0x800000          // =8388608
               	cmp	w0, w17
               	mov	x16, #0x3               // =3
               	mov	x17, #-0x1              // =-1
               	csel	x0, x16, x17, eq
               	cmp	w0, w1
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, x1, #0xc
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
