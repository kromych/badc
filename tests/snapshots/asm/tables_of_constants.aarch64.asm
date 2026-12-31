
tables_of_constants.aarch64:	file format elf64-littleaarch64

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

<by_index>:
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrsw	x0, [x1, w0, sxtw #2]
               	ret

<in_a_structure>:
               	stp	d8, d9, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x1, #0x0                // =0
               	cmp	w0, #0x1
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0x18               // =24
               	madd	x0, x1, x2, x0
               	ldrsw	x1, [x0, #0x4]
               	scvtf	d8, x1
               	ldr	d9, [x0, #0x8]
               	ldr	x0, [x0, #0x10]
               	bl	<addr>
               	ucvtf	d0, x0
               	fmadd	d0, d8, d9, d0
               	ldp	x29, x30, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x20
               	ret
               	mov	x1, #0x1                // =1
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x1, #0x2                // =2
               	cmp	w0, #0x3
               	b.eq	<addr>
               	fmov	d0, #-1.00000000
               	ldp	x29, x30, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x20
               	ret

<of_a_copy>:
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x0, [x1, w0, sxtw #3]
               	mov	x17, #0x64              // =100
               	mul	x0, x0, x17
               	add	x0, x0, #0x6
               	ret

<with_a_choice>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x2, sp
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	add	x3, sp, #0x10
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x3]
               	cmp	w0, #0x0
               	csel	x0, x2, x3, ne
               	ldrsw	x0, [x0, w1, sxtw #2]
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<in_a_helper>:
               	mov	x2, x0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	cmp	w0, w2
               	b.ge	<addr>
               	add	x1, x1, x1, lsl #1
               	ldrsw	x4, [x3, x0, lsl #2]
               	add	x1, x1, x4
               	add	x0, x0, #0x1
               	cmp	w0, w2
               	b.lt	<addr>
               	mov	x0, x1
               	ret

<written>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	add	x2, sp, #0x8
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldr	x16, [x3, #0x10]
               	str	x16, [x2, #0x10]
               	ldrsw	x3, [x2, w0, sxtw #2]
               	add	x3, x3, #0x64
               	str	w3, [x2, w0, sxtw #2]
               	ldrsw	x0, [x2, w1, sxtw #2]
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<on_one_way>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	add	x2, sp, #0x8
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldr	x16, [x3, #0x10]
               	str	x16, [x2, #0x10]
               	cmp	w0, #0x2
               	b.le	<addr>
               	mov	x3, #0x9                // =9
               	str	w3, [x2, w1, sxtw #2]
               	ldrsw	x0, [x2, w0, sxtw #2]
               	ldrsw	x1, [x2, w1, sxtw #2]
               	add	x0, x0, x1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<apart>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x2, x0
               	add	x0, sp, #0x10
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	cmp	x2, x0
               	b.ne	<addr>
               	mov	x0, #-0x3e8             // =-1000
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cbnz	w1, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	and	x2, x1, #0x3
               	ldrsw	x17, [x0, x2, lsl #2]
               	str	x17, [sp, #0x8]
               	sub	x1, x1, #0x1
               	bl	<addr>
               	ldr	x16, [sp, #0x8]
               	add	x0, x16, x0
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<kept_for_later>:
               	stp	x20, x21, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	add	x1, sp, #0x10
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	adrp	x0, <page>
               	ldr	x2, [x0, #0x70]
               	cmp	x2, x1
               	cset	x21, eq
               	str	x1, [x0, #0x70]
               	cbnz	w20, <addr>
               	mov	x0, #0x0                // =0
               	mov	x1, #0x64               // =100
               	madd	x0, x21, x1, x0
               	add	x1, sp, #0x10
               	and	x2, x20, #0x3
               	ldrsw	x1, [x1, x2, lsl #2]
               	add	x0, x0, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	sub	x0, x20, #0x1
               	bl	<addr>
               	b	<addr>

<two_at_once>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x1, sp
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x2, sp, #0x10
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	cmp	x1, x2
               	b.ne	<addr>
               	mov	x0, #-0x1               // =-1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [x1, w0, sxtw #2]
               	ldrsw	x0, [x2, w0, sxtw #2]
               	add	x0, x1, x0
               	b	<addr>

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x0, #0x1                // =1
               	str	w0, [sp, #0x8]
               	mov	x0, #0x2                // =2
               	str	w0, [sp, #0x10]
               	mov	x0, #0x3                // =3
               	str	w0, [sp, #0x18]
               	ldrsw	x0, [sp, #0x18]
               	bl	<addr>
               	cmp	w0, #0x2c
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x8]
               	lsl	x17, x0, #3
               	sub	x0, x17, x0
               	bl	<addr>
               	cmp	w0, #0x58
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x10]
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x110]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x18]
               	bl	<addr>
               	mov	x16, #0x4054000000000000 // =4635329916471083008
               	fmov	d1, x16
               	fcmp	d0, d1
               	b.ne	<addr>
               	mov	x0, #0x9                // =9
               	bl	<addr>
               	fmov	d1, #-1.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x8]
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	cmp	x0, #0xce
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x8]
               	ldrsw	x1, [sp, #0x10]
               	bl	<addr>
               	cmp	w0, #0x3
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0x10]
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	cmp	w0, #0x1e
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x18]
               	bl	<addr>
               	cmp	w0, #0x3c
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x10]
               	ldrsw	x1, [sp, #0x10]
               	bl	<addr>
               	cmp	w0, #0x67
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x10]
               	ldrsw	x1, [sp, #0x18]
               	bl	<addr>
               	cmp	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x8]
               	ldrsw	x1, [sp, #0x10]
               	bl	<addr>
               	cmp	w0, #0x5
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x18]
               	ldrsw	x1, [sp, #0x18]
               	bl	<addr>
               	cmp	w0, #0x12
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0x8]
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	cmp	w0, #0xe
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [sp, #0x18]
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	cmp	w0, #0x23
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x18]
               	bl	<addr>
               	cmp	w0, #0x22
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x10]
               	bl	<addr>
               	cmp	w0, #0x6
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
