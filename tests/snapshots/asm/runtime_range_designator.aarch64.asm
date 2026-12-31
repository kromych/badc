
runtime_range_designator.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x50
               	adrp	x2, <page>
               	mov	x0, #0x0                // =0
               	mov	x1, #0x1                // =1
               	str	w1, [x2, #0x20]
               	mov	x3, #0xb                // =11
               	add	x1, sp, #0x8
               	mov	x4, #0xb                // =11
               	movk	x4, #0xb, lsl #32
               	str	x4, [sp, #0x8]
               	str	x4, [sp, #0x10]
               	str	x4, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x4, [sp, #0x28]
               	str	x4, [sp, #0x30]
               	str	x4, [sp, #0x38]
               	str	x4, [sp, #0x40]
               	str	w3, [sp, #0x48]
               	ldrsw	x2, [x2, #0x20]
               	cmp	w2, #0x1
               	b.eq	<addr>
               	mov	x0, #0x65               // =101
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x2, [x1, x0, lsl #2]
               	cmp	w2, #0xb
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x11
               	b.lt	<addr>
               	adrp	x0, <page>
               	mov	x1, #0x2                // =2
               	str	w1, [x0, #0x20]
               	adrp	x1, <page>
               	mov	x0, #0x0                // =0
               	mov	x2, #0x5                // =5
               	str	w2, [x1, #0x20]
               	fmov	s0, #3.00000000
               	str	s0, [sp, #0x40]
               	ldr	w2, [sp, #0x40]
               	str	w2, [sp, #0x48]
               	ldr	s1, [sp, #0x40]
               	fcmp	s1, s0
               	b.ne	<addr>
               	ldr	s1, [sp, #0x48]
               	fcmp	s1, s0
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, #0x1                // =1
               	str	w2, [x1, #0x20]
               	mov	x3, #0x13               // =19
               	add	x2, sp, #0x8
               	mov	x4, #0x13               // =19
               	movk	x4, #0x13, lsl #32
               	str	x4, [sp, #0x8]
               	str	x4, [sp, #0x10]
               	str	x4, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x4, [sp, #0x28]
               	str	x4, [sp, #0x30]
               	str	x4, [sp, #0x38]
               	str	x4, [sp, #0x40]
               	str	w3, [sp, #0x48]
               	ldrsw	x1, [x1, #0x20]
               	cmp	w1, #0x1
               	b.eq	<addr>
               	mov	x0, #0x69               // =105
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	w1, [x2, x0, lsl #2]
               	cmp	w1, #0x13
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x11
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xe                // =14
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
