
sys_queue_and_timeval_macros.aarch64:	file format elf64-littleaarch64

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

<lists>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x100
               	add	x8, sp, #0x28
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x8]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x8, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x8, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x8, #0x30]
               	ldp	x16, x17, [x0, #0x40]
               	stp	x16, x17, [x8, #0x40]
               	ldp	x16, x17, [x0, #0x50]
               	stp	x16, x17, [x8, #0x50]
               	ldp	x16, x17, [x0, #0x60]
               	stp	x16, x17, [x8, #0x60]
               	ldp	x16, x17, [x0, #0x70]
               	stp	x16, x17, [x8, #0x70]
               	ldp	x16, x17, [x0, #0x80]
               	stp	x16, x17, [x8, #0x80]
               	ldp	x16, x17, [x0, #0x90]
               	stp	x16, x17, [x8, #0x90]
               	ldp	x16, x17, [x0, #0xa0]
               	stp	x16, x17, [x8, #0xa0]
               	ldp	x16, x17, [x0, #0xb0]
               	stp	x16, x17, [x8, #0xb0]
               	ldp	x16, x17, [x0, #0xc0]
               	stp	x16, x17, [x8, #0xc0]
               	ldr	x16, [x0, #0xd0]
               	str	x16, [x8, #0xd0]
               	mov	x3, #0x0                // =0
               	str	x3, [sp]
               	add	x0, sp, #0x8
               	str	x3, [sp, #0x8]
               	str	x0, [sp, #0x10]
               	add	x0, sp, #0x18
               	str	x0, [sp, #0x18]
               	str	x0, [sp, #0x20]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cbnz	x0, <addr>
               	mov	x4, #0x48               // =72
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x9, sp
               	add	x6, sp, #0x18
               	add	x2, sp, #0x28
               	mov	x0, x3
               	b	<addr>
               	madd	x3, x0, x4, x2
               	str	x3, [sp, #0x20]
               	add	x0, x0, #0x1
               	mov	x3, x1
               	cmp	w0, #0x3
               	b.ge	<addr>
               	mul	x7, x0, x4
               	add	x1, x8, x7
               	str	x3, [x1, #0x8]
               	ldr	x3, [sp]
               	str	x3, [x1, #0x10]
               	cbz	x3, <addr>
               	ldr	x3, [sp]
               	add	x10, x1, #0x10
               	str	x10, [x3, #0x18]
               	str	x1, [sp]
               	str	x9, [x1, #0x18]
               	add	x3, x2, x7
               	str	xzr, [x3, #0x20]
               	ldr	x7, [x5, #0x8]
               	str	x3, [x7]
               	mul	x7, x0, x4
               	add	x3, x2, x7
               	add	x10, x3, #0x20
               	str	x10, [x5, #0x8]
               	str	xzr, [x3, #0x28]
               	ldr	x10, [sp, #0x10]
               	str	x10, [x3, #0x30]
               	ldr	x10, [sp, #0x10]
               	add	x3, x2, x7
               	str	x3, [x10]
               	add	x7, x3, #0x28
               	str	x7, [sp, #0x10]
               	str	x6, [x3, #0x38]
               	ldr	x7, [sp, #0x20]
               	str	x7, [x3, #0x40]
               	ldr	x3, [sp, #0x18]
               	cmp	x3, x6
               	b.ne	<addr>
               	madd	x3, x0, x4, x2
               	str	x3, [sp, #0x18]
               	b	<addr>
               	ldr	x3, [sp, #0x20]
               	madd	x7, x0, x4, x2
               	str	x7, [x3, #0x38]
               	b	<addr>
               	mov	x1, #0x0                // =0
               	mov	x2, #0xa                // =10
               	mov	x0, x3
               	cbz	x0, <addr>
               	ldrsw	x4, [x0]
               	madd	x1, x1, x2, x4
               	ldr	x0, [x0, #0x8]
               	cbnz	x0, <addr>
               	cmp	x1, #0x141
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x0                // =0
               	ldr	x0, [sp]
               	mov	x2, #0xa                // =10
               	cbz	x0, <addr>
               	ldrsw	x4, [x0]
               	madd	x1, x1, x2, x4
               	ldr	x0, [x0, #0x10]
               	cbnz	x0, <addr>
               	cmp	x1, #0x141
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x0                // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x2, #0xa                // =10
               	cbz	x0, <addr>
               	ldrsw	x4, [x0]
               	madd	x1, x1, x2, x4
               	ldr	x0, [x0, #0x20]
               	cbnz	x0, <addr>
               	cmp	x1, #0x7b
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x0                // =0
               	ldr	x0, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	ldr	x0, [x0]
               	mov	x2, #0xa                // =10
               	cbz	x0, <addr>
               	ldrsw	x4, [x0]
               	madd	x1, x1, x2, x4
               	ldr	x0, [x0, #0x30]
               	ldr	x0, [x0, #0x8]
               	ldr	x0, [x0]
               	cbnz	x0, <addr>
               	cmp	x1, #0x141
               	b.ne	<addr>
               	ldr	x0, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	ldr	x1, [x0]
               	add	x0, sp, #0x28
               	add	x2, x0, #0x90
               	cmp	x1, x2
               	b.ne	<addr>
               	ldr	x1, [sp, #0xa0]
               	ldr	x1, [x1, #0x8]
               	ldr	x1, [x1]
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x18
               	ldr	x0, [sp, #0x18]
               	mov	x4, #0xa                // =10
               	cmp	x0, x2
               	b.eq	<addr>
               	ldrsw	x5, [x0]
               	madd	x1, x1, x4, x5
               	ldr	x0, [x0, #0x38]
               	cmp	x0, x2
               	b.ne	<addr>
               	cmp	x1, #0x7b
               	b.ne	<addr>
               	ldr	x1, [sp, #0x20]
               	add	x0, sp, #0x28
               	add	x2, x0, #0x90
               	cmp	x1, x2
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, x0, #0x48
               	cmp	x3, x1
               	b.ne	<addr>
               	ldr	x3, [x3, #0x8]
               	add	x2, sp, #0x28
               	ldr	x0, [sp, #0x80]
               	cbz	x0, <addr>
               	ldr	x1, [sp, #0x88]
               	str	x1, [x0, #0x18]
               	ldr	x0, [sp, #0x88]
               	ldr	x1, [sp, #0x80]
               	str	x1, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x0, [x1]
               	add	x2, x2, #0x48
               	cmp	x0, x2
               	b.ne	<addr>
               	ldr	x0, [x0, #0x20]
               	str	x0, [x1]
               	cbnz	x0, <addr>
               	str	x1, [x1, #0x8]
               	ldr	x0, [sp, #0x98]
               	cbz	x0, <addr>
               	ldr	x1, [sp, #0xa0]
               	str	x1, [x0, #0x30]
               	ldr	x0, [sp, #0xa0]
               	ldr	x1, [sp, #0x98]
               	str	x1, [x0]
               	ldr	x0, [sp, #0xa8]
               	add	x1, sp, #0x18
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	x0, [sp, #0xb0]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0xb0]
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	x0, [sp, #0xa8]
               	str	x0, [sp, #0x18]
               	mov	x0, #0x0                // =0
               	mov	x1, #0xa                // =10
               	cbz	x3, <addr>
               	ldrsw	x2, [x3]
               	madd	x0, x0, x1, x2
               	ldr	x3, [x3, #0x8]
               	cbnz	x3, <addr>
               	ldr	x1, [sp]
               	mov	x2, #0xa                // =10
               	cbz	x1, <addr>
               	ldrsw	x3, [x1]
               	madd	x0, x0, x2, x3
               	ldr	x1, [x1, #0x10]
               	cbnz	x1, <addr>
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	mov	x2, #0xa                // =10
               	cbz	x1, <addr>
               	ldrsw	x3, [x1]
               	madd	x0, x0, x2, x3
               	ldr	x1, [x1, #0x20]
               	cbnz	x1, <addr>
               	ldr	x1, [sp, #0x8]
               	mov	x2, #0xa                // =10
               	cbz	x1, <addr>
               	ldrsw	x3, [x1]
               	madd	x0, x0, x2, x3
               	ldr	x1, [x1, #0x28]
               	cbnz	x1, <addr>
               	add	x2, sp, #0x18
               	ldr	x1, [sp, #0x18]
               	mov	x3, #0xa                // =10
               	cmp	x1, x2
               	b.eq	<addr>
               	ldrsw	x4, [x1]
               	madd	x0, x0, x3, x4
               	ldr	x1, [x1, #0x38]
               	cmp	x1, x2
               	b.ne	<addr>
               	mov	x17, #0x45b1            // =17841
               	movk	x17, #0xbaa1, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x28
               	ldr	x1, [sp, #0xe8]
               	str	x1, [sp, #0xa0]
               	add	x2, x0, #0x90
               	str	x2, [sp, #0x98]
               	add	x2, x0, #0x48
               	str	x2, [x1]
               	add	x1, x0, #0x70
               	str	x1, [sp, #0xe8]
               	ldr	x1, [sp, #0x38]
               	str	x1, [sp, #0x80]
               	cbz	x1, <addr>
               	add	x3, x0, #0x58
               	str	x3, [x1, #0x18]
               	str	x2, [sp, #0x38]
               	add	x0, x0, #0x10
               	str	x0, [sp, #0x88]
               	mov	x0, #0x0                // =0
               	ldr	x1, [sp, #0x8]
               	mov	x2, #0xa                // =10
               	cbz	x1, <addr>
               	ldrsw	x3, [x1]
               	madd	x0, x0, x2, x3
               	ldr	x1, [x1, #0x28]
               	cbnz	x1, <addr>
               	ldr	x1, [sp]
               	mov	x2, #0xa                // =10
               	cbz	x1, <addr>
               	ldrsw	x3, [x1]
               	madd	x0, x0, x2, x3
               	ldr	x1, [x1, #0x10]
               	cbnz	x1, <addr>
               	mov	x17, #0xe1b0            // =57776
               	movk	x17, #0x1, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	ldr	x1, [x1, #0x20]
               	str	x1, [x0]
               	cbnz	x1, <addr>
               	str	x0, [x0, #0x8]
               	ldr	x0, [x0]
               	add	x1, sp, #0x28
               	add	x1, x1, #0x90
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	x0, [sp, #0xd8]
               	cbz	x0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x1, [sp, #0xa8]
               	str	x1, [x0, #0x38]
               	b	<addr>
               	ldr	x2, [sp, #0xb0]
               	str	x2, [x0, #0x40]
               	b	<addr>
               	ldr	x0, [sp, #0xa0]
               	str	x0, [sp, #0x10]
               	b	<addr>
               	mov	x0, x1
               	ldr	x1, [x0, #0x20]
               	cmp	x1, x2
               	b.ne	<addr>
               	ldr	x1, [x1, #0x20]
               	str	x1, [x0, #0x20]
               	cbnz	x1, <addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x0, x0, #0x20
               	str	x0, [x1, #0x8]
               	b	<addr>
               	mov	x2, x3
               	ldr	x0, [x2, #0x8]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x2, x0
               	ldr	x0, [x2, #0x8]
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	x0, [x0, #0x8]
               	str	x0, [x2, #0x8]
               	b	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x2, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	mov	x1, #0x0                // =0
               	add	x3, sp, #0x20
               	str	x1, [sp, #0x20]
               	str	x1, [sp, #0x8]
               	str	x2, [x3]
               	add	x2, x2, #0x8
               	str	x2, [sp, #0x28]
               	ldr	x2, [sp, #0x20]
               	str	x2, [sp, #0x18]
               	cbnz	x2, <addr>
               	add	x2, x0, #0x8
               	str	x2, [sp, #0x28]
               	str	x0, [sp, #0x20]
               	mov	x2, #0xa                // =10
               	cbz	x0, <addr>
               	ldrsw	x3, [x0]
               	madd	x1, x1, x2, x3
               	ldr	x0, [x0, #0x8]
               	cbnz	x0, <addr>
               	add	x4, sp, #0x20
               	ldr	x0, [sp, #0x20]
               	mov	x3, sp
               	cmp	x0, x3
               	b.ne	<addr>
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x20]
               	cbnz	x0, <addr>
               	str	x4, [sp, #0x28]
               	cmp	w1, #0x15
               	b.ne	<addr>
               	ldr	x0, [sp, #0x20]
               	add	x1, sp, #0x10
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x18]
               	cbnz	x0, <addr>
               	mov	x0, #0x0                // =0
               	cbz	w0, <addr>
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	b	<addr>
               	mov	x0, #0xe                // =14
               	b	<addr>
               	mov	x0, x2
               	ldr	x2, [x0, #0x8]
               	cmp	x2, x3
               	b.ne	<addr>
               	ldr	x2, [x2, #0x8]
               	str	x2, [x0, #0x8]
               	cbnz	x2, <addr>
               	add	x0, x0, #0x8
               	str	x0, [sp, #0x28]
               	b	<addr>
