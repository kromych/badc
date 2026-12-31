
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
               	stp	x20, x21, [sp, #-0x60]!
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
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
               	ldp	x29, x30, [sp, #0x50]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x44]
               	bl	<addr>
               	mov	x17, #0x3               // =3
               	movk	x17, #0x7fc0, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x50]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	mov	x16, #0x1               // =1
               	str	x16, [sp, #0x18]
               	mov	x0, #0x100000001        // =4294967297
               	str	x0, [sp, #0x28]
               	mov	x0, #0x1                // =1
               	movk	x0, #0x8, lsl #32
               	str	x0, [sp, #0x30]
               	mov	x0, #0x5                // =5
               	movk	x0, #0x5, lsl #32
               	str	x0, [sp, #0x38]
               	mov	x0, #0xc                // =12
               	movk	x0, #0xd, lsl #32
               	str	x0, [sp, #0x40]
               	mov	x0, #0x13               // =19
               	movk	x0, #0x5, lsl #32
               	str	x0, [sp, #0x48]
               	add	x0, sp, #0x28
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x28               // =40
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0x50]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	mov	x21, #0x0               // =0
               	mov	x20, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldrsw	x0, [x0, x20, lsl #2]
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	bl	<addr>
               	cbnz	w0, <addr>
               	ldr	x0, [sp, #0x18]
               	cmp	w0, w20
               	b.eq	<addr>
               	b	<addr>
               	cmp	w0, #0xc00, lsl #12     // =0xc00000
               	b.ne	<addr>
               	mov	x0, x21
               	b	<addr>
               	cmp	w0, #0x400, lsl #12     // =0x400000
               	b.ne	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	cmp	w0, #0x800, lsl #12     // =0x800000
               	mov	x16, #0x3               // =3
               	mov	x17, #-0x1              // =-1
               	csel	x0, x16, x17, eq
               	cmp	w0, w20
               	b.ne	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x50]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	add	x0, x20, #0xc
               	ldp	x29, x30, [sp, #0x50]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	mov	x0, #0xb                // =11
               	ldp	x29, x30, [sp, #0x50]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x50]
               	ldp	x20, x21, [sp], #0x60
               	ret
