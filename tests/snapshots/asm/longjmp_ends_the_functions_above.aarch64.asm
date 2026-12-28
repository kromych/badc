
longjmp_ends_the_functions_above.aarch64:	file format elf64-littleaarch64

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

<dive>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x100
               	and	x1, x0, #0xff
               	strb	w1, [sp]
               	adrp	x1, <page>
               	ldrsw	x2, [x1, #0x290]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x290]
               	cbz	w0, <addr>
               	cmp	w0, #0x64
               	b.eq	<addr>
               	subs	w0, w0, #0x1
               	and	x2, x0, #0xff
               	strb	w2, [sp, #0x40]
               	ldrsw	x2, [x1, #0x290]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x290]
               	b.eq	<addr>
               	cmp	w0, #0x64
               	b.eq	<addr>
               	subs	w0, w0, #0x1
               	and	x2, x0, #0xff
               	strb	w2, [sp, #0x80]
               	ldrsw	x2, [x1, #0x290]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x290]
               	b.eq	<addr>
               	cmp	w0, #0x64
               	b.eq	<addr>
               	subs	w0, w0, #0x1
               	and	x2, x0, #0xff
               	strb	w2, [sp, #0xc0]
               	ldrsw	x2, [x1, #0x290]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x290]
               	b.eq	<addr>
               	cmp	w0, #0x64
               	b.eq	<addr>
               	sub	x0, x0, #0x1
               	bl	<addr>
               	adrp	x0, <page>
               	ldrb	w1, [sp, #0xc0]
               	sub	x1, x1, #0x3e8
               	str	w1, [x0, #0x290]
               	ldrb	w1, [sp, #0x80]
               	sub	x1, x1, #0x3e8
               	str	w1, [x0, #0x290]
               	ldrb	w1, [sp, #0x40]
               	sub	x1, x1, #0x3e8
               	str	w1, [x0, #0x290]
               	ldrb	w1, [sp]
               	sub	x1, x1, #0x3e8
               	str	w1, [x0, #0x290]
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	brk	#0x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	brk	#0x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	brk	#0x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	brk	#0x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	brk	#0x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	brk	#0x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	brk	#0x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	brk	#0x1

<compare>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	ldrsw	x0, [x0]
               	cmp	w0, #0x3
               	b.eq	<addr>
               	ldrsw	x1, [x1]
               	cmp	w1, #0x3
               	b.eq	<addr>
               	sub	x0, x0, x1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x9                // =9
               	bl	<addr>
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	str	wzr, [sp, #0x10]
               	str	wzr, [sp, #0x18]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x10]
               	cbnz	w1, <addr>
               	cbnz	w0, <addr>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x290]
               	cbz	w1, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [sp, #0x10]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	cmp	w0, #0x1
               	b.ne	<addr>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x290]
               	cmp	w1, #0x6
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [sp, #0x10]
               	cmp	w1, #0x2
               	b.ne	<addr>
               	cmn	w0, #0x4
               	b.ne	<addr>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x290]
               	cmp	w1, #0xa
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [sp, #0x10]
               	cmp	w1, #0x3
               	b.ne	<addr>
               	cmp	w0, #0x9
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x10]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x10]
               	ldrsw	x0, [sp, #0x10]
               	cmp	w0, #0x1
               	b.ne	<addr>
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	ldrsw	x0, [sp, #0x10]
               	cmp	w0, #0x2
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	str	x0, [sp, #0x8]
               	ldr	x16, [sp, #0x8]
               	cbnz	w16, <addr>
               	mov	x0, #0x67               // =103
               	bl	<addr>
               	ldr	x16, [sp, #0x8]
               	cmp	w16, #0x7
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x10]
               	cmp	w0, #0x3
               	b.ne	<addr>
               	add	x0, sp, #0x28
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	w16, [x1, #0x10]
               	str	w16, [x0, #0x10]
               	mov	x1, #0x5                // =5
               	mov	x2, #0x4                // =4
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	bl	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	wzr, [sp, #0x20]
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldrsw	x1, [sp, #0x18]
               	add	x0, x1, x0
               	str	w0, [sp, #0x18]
               	ldrsw	x0, [sp, #0x20]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x20]
               	ldrsw	x0, [sp, #0x20]
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldrsw	x0, [sp, #0x18]
               	cmp	w0, #0x6
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x10]
               	cmp	w0, #0x4
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #-0x4               // =-4
               	bl	<addr>
               	brk	#0x1
               	add	x1, x0, #0x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	brk	#0x1
