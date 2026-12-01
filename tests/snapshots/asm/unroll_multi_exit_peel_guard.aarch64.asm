
unroll_multi_exit_peel_guard.aarch64:	file format elf64-littleaarch64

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

<tier_idx>:
               	mov	x0, #0x3                // =3
               	ret

<tier_span>:
               	mov	x1, #0x0                // =0
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x2, x1
               	ldr	x4, [x3, x1, lsl #3]
               	add	x2, x2, x4
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.le	<addr>
               	mul	x0, x2, x0
               	ret

<walk>:
               	mov	x2, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x1, [x3]
               	mul	x1, x1, x0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	x5, [x4]
               	cmp	x5, #0x0
               	b.ge	<addr>
               	add	x0, x1, x2
               	ret
               	mov	x2, #0x1                // =1
               	ldr	x5, [x3, #0x8]
               	mov	x17, #0xa               // =10
               	mul	x5, x5, x17
               	madd	x1, x5, x0, x1
               	ldr	x5, [x4, #0x8]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x2, #0x2                // =2
               	ldr	x5, [x3, #0x10]
               	mov	x17, #0x64              // =100
               	mul	x5, x5, x17
               	madd	x1, x5, x0, x1
               	ldr	x5, [x4, #0x10]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x2, #0x3                // =3
               	ldr	x3, [x3, #0x18]
               	mov	x17, #0x3e8             // =1000
               	mul	x3, x3, x17
               	madd	x1, x3, x0, x1
               	ldr	x0, [x4, #0x18]
               	cmp	x0, #0x0
               	b.lt	<addr>
               	mov	x2, #0x4                // =4
               	b	<addr>

<scan>:
               	mov	x3, x0
               	mov	x1, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x0, [x2]
               	cmp	x0, #0x0
               	b.ge	<addr>
               	mvn	x0, x1
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	x1, [x4]
               	cmp	x1, x3
               	b.ge	<addr>
               	ret
               	ldr	x1, [x2, #0x8]
               	cmp	x1, #0x0
               	b.ge	<addr>
               	mov	x1, x0
               	b	<addr>
               	mov	x17, #0xa               // =10
               	mul	x1, x1, x17
               	add	x1, x0, x1
               	ldr	x0, [x4, #0x8]
               	cmp	x0, x3
               	b.ge	<addr>
               	mov	x0, x1
               	b	<addr>
               	ldr	x0, [x2, #0x10]
               	cmp	x0, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x0, x0, x17
               	add	x1, x1, x0
               	ldr	x0, [x4, #0x10]
               	cmp	x0, x3
               	b.ge	<addr>
               	mov	x0, x1
               	b	<addr>
               	ldr	x0, [x2, #0x18]
               	cmp	x0, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x0, x0, x17
               	add	x0, x1, x0
               	ldr	x1, [x4, #0x18]
               	cmp	x1, x3
               	b	<addr>

<main>:
               	mov	x0, #0x1                // =1
               	mov	x3, #0x2                // =2
               	mov	x4, #0x3                // =3
               	mov	x1, #0x4                // =4
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	str	x0, [x2]
               	str	x3, [x2, #0x8]
               	str	x4, [x2, #0x10]
               	str	x1, [x2, #0x18]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	str	x0, [x3]
               	str	x0, [x3, #0x8]
               	str	x0, [x3, #0x10]
               	str	x0, [x3, #0x18]
               	mov	x0, #0x0                // =0
               	ldr	x5, [x2]
               	ldr	x6, [x2, #0x8]
               	mov	x17, #0xa               // =10
               	mul	x6, x6, x17
               	add	x5, x5, x6
               	ldr	x6, [x2, #0x10]
               	mov	x17, #0x64              // =100
               	mul	x6, x6, x17
               	add	x5, x5, x6
               	ldr	x6, [x2, #0x18]
               	mov	x17, #0x3e8             // =1000
               	mul	x6, x6, x17
               	add	x5, x5, x6
               	ldr	x6, [x3, #0x18]
               	cmp	x6, #0x0
               	b.ge	<addr>
               	mov	x1, x4
               	add	x10, x5, x1
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	adrp	x9, <page>
               	ldrsw	x8, [x9, #0xc]
               	mov	x1, x0
               	cmp	w0, w8
               	b.ge	<addr>
               	ldr	x5, [x2, x0, lsl #3]
               	cmp	w0, #0x3
               	csel	x6, x0, x4, lt
               	ldr	x6, [x7, x6, lsl #3]
               	madd	x1, x5, x6, x1
               	ldr	x5, [x3, x0, lsl #3]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w8
               	b.lt	<addr>
               	add	x0, x1, x0
               	cmp	x10, x0
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x1, [x2]
               	lsl	x1, x1, #1
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x4, [x3]
               	cmp	x4, #0x0
               	b.ge	<addr>
               	mov	x4, x0
               	add	x8, x1, x4
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	ldrsw	x7, [x9, #0xc]
               	mov	x1, x0
               	cmp	w0, w7
               	b.ge	<addr>
               	ldr	x4, [x2, x0, lsl #3]
               	cmp	w0, #0x3
               	mov	x17, #0x3               // =3
               	csel	x5, x0, x17, lt
               	ldr	x5, [x6, x5, lsl #3]
               	mul	x4, x4, x5
               	add	x1, x1, x4, lsl #1
               	ldr	x4, [x3, x0, lsl #3]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w7
               	b.lt	<addr>
               	add	x0, x1, x0
               	cmp	x8, x0
               	b.ne	<addr>
               	mov	x1, #0x3                // =3
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x2, [x3]
               	mul	x2, x2, x1
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	x5, [x4]
               	cmp	x5, #0x0
               	b.ge	<addr>
               	mov	x5, x0
               	add	x9, x2, x5
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	adrp	x2, <page>
               	ldrsw	x8, [x2, #0xc]
               	mov	x2, x0
               	cmp	w0, w8
               	b.ge	<addr>
               	ldr	x5, [x3, x0, lsl #3]
               	cmp	w0, #0x3
               	csel	x6, x0, x1, lt
               	ldr	x6, [x7, x6, lsl #3]
               	mul	x5, x5, x6
               	madd	x2, x5, x1, x2
               	ldr	x5, [x4, x0, lsl #3]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w8
               	b.lt	<addr>
               	add	x0, x2, x0
               	cmp	x9, x0
               	b.ne	<addr>
               	mov	x5, #-0x2               // =-2
               	mov	x0, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	x1, [x4]
               	cmp	x1, #0x0
               	b.ge	<addr>
               	mov	x1, x0
               	mvn	x1, x1
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	adrp	x2, <page>
               	adrp	x8, <page>
               	add	x8, x8, <lo12>
               	ldrsw	x9, [x2, #0xc]
               	mov	x2, x0
               	cmp	w0, w9
               	b.ge	<addr>
               	ldr	x3, [x4, x0, lsl #3]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	ldr	x6, [x7, x0, lsl #3]
               	madd	x2, x6, x3, x2
               	ldr	x3, [x8, x0, lsl #3]
               	cmp	x3, x5
               	b.lt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w9
               	b.lt	<addr>
               	cmp	x1, x2
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	mov	x4, #-0x1               // =-1
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x1, [x3]
               	cmp	x1, #0x0
               	b.ge	<addr>
               	mov	x1, x0
               	mvn	x1, x1
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	adrp	x2, <page>
               	adrp	x8, <page>
               	add	x8, x8, <lo12>
               	ldrsw	x9, [x2, #0xc]
               	mov	x2, x0
               	cmp	w0, w9
               	b.ge	<addr>
               	ldr	x5, [x3, x0, lsl #3]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	ldr	x6, [x7, x0, lsl #3]
               	madd	x2, x6, x5, x2
               	ldr	x5, [x8, x0, lsl #3]
               	cmp	x5, x4
               	b.lt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w9
               	b.lt	<addr>
               	cmp	x1, x2
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x1, [x3]
               	cmp	x1, #0x0
               	b.ge	<addr>
               	mov	x1, x0
               	mvn	x1, x1
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x2, <page>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldrsw	x8, [x2, #0xc]
               	mov	x2, x0
               	cmp	w0, w8
               	b.ge	<addr>
               	ldr	x4, [x3, x0, lsl #3]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	ldr	x5, [x6, x0, lsl #3]
               	madd	x2, x5, x4, x2
               	ldr	x4, [x7, x0, lsl #3]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w8
               	b.lt	<addr>
               	cmp	x1, x2
               	b.ne	<addr>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x0, [x3]
               	cmp	x0, #0x0
               	b.ge	<addr>
               	mov	x0, x1
               	mvn	x0, x0
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x2, <page>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldrsw	x8, [x2, #0xc]
               	mov	x2, x1
               	cmp	w1, w8
               	b.ge	<addr>
               	ldr	x4, [x3, x1, lsl #3]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	ldr	x5, [x6, x1, lsl #3]
               	madd	x2, x5, x4, x2
               	ldr	x4, [x7, x1, lsl #3]
               	cmp	x4, #0x1
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w8
               	b.lt	<addr>
               	cmp	x0, x2
               	b.ne	<addr>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x0, [x3]
               	cmp	x0, #0x0
               	b.ge	<addr>
               	mov	x0, x1
               	mvn	x0, x0
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	adrp	x5, <page>
               	adrp	x8, <page>
               	add	x8, x8, <lo12>
               	ldrsw	x9, [x5, #0xc]
               	mov	x2, x1
               	cmp	w1, w9
               	b.ge	<addr>
               	ldr	x4, [x3, x1, lsl #3]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	ldr	x6, [x7, x1, lsl #3]
               	madd	x2, x6, x4, x2
               	ldr	x4, [x8, x1, lsl #3]
               	cmp	x4, #0x2
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w9
               	b.lt	<addr>
               	cmp	x0, x2
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	mov	x6, #0x2                // =2
               	mov	x2, #-0x1               // =-1
               	mov	x4, #0x3                // =3
               	mov	x3, #0x4                // =4
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	x0, [x1]
               	str	x6, [x1, #0x8]
               	str	x4, [x1, #0x10]
               	str	x3, [x1, #0x18]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	str	x0, [x3]
               	str	x0, [x3, #0x8]
               	str	x2, [x3, #0x10]
               	str	x0, [x3, #0x18]
               	mov	x0, #0x0                // =0
               	ldr	x2, [x1]
               	ldr	x6, [x1, #0x8]
               	mov	x17, #0xa               // =10
               	mul	x6, x6, x17
               	add	x2, x2, x6
               	ldr	x6, [x1, #0x10]
               	mov	x17, #0x64              // =100
               	mul	x6, x6, x17
               	add	x2, x2, x6
               	add	x9, x2, #0x2
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	ldrsw	x8, [x5, #0xc]
               	mov	x2, x0
               	cmp	w0, w8
               	b.ge	<addr>
               	ldr	x5, [x1, x0, lsl #3]
               	cmp	w0, #0x3
               	csel	x6, x0, x4, lt
               	ldr	x6, [x7, x6, lsl #3]
               	madd	x2, x5, x6, x2
               	ldr	x5, [x3, x0, lsl #3]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w8
               	b.lt	<addr>
               	add	x0, x2, x0
               	cmp	x9, x0
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ret
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x1, [x3]
               	lsl	x1, x1, #1
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	x2, [x4]
               	cmp	x2, #0x0
               	b.ge	<addr>
               	mov	x2, x0
               	add	x9, x1, x2
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	adrp	x6, <page>
               	ldrsw	x8, [x6, #0xc]
               	mov	x1, x0
               	cmp	w0, w8
               	b.ge	<addr>
               	ldr	x2, [x3, x0, lsl #3]
               	cmp	w0, #0x3
               	mov	x17, #0x3               // =3
               	csel	x5, x0, x17, lt
               	ldr	x5, [x7, x5, lsl #3]
               	mul	x2, x2, x5
               	add	x1, x1, x2, lsl #1
               	ldr	x2, [x4, x0, lsl #3]
               	cmp	x2, #0x0
               	b.lt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w8
               	b.lt	<addr>
               	add	x0, x1, x0
               	cmp	x9, x0
               	b.ne	<addr>
               	mov	x2, #0x3                // =3
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x1, [x3]
               	mul	x1, x1, x2
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	x5, [x4]
               	cmp	x5, #0x0
               	b.ge	<addr>
               	mov	x5, x0
               	add	x9, x1, x5
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	ldrsw	x8, [x6, #0xc]
               	mov	x1, x0
               	cmp	w0, w8
               	b.ge	<addr>
               	ldr	x5, [x3, x0, lsl #3]
               	cmp	w0, #0x3
               	csel	x6, x0, x2, lt
               	ldr	x6, [x7, x6, lsl #3]
               	mul	x5, x5, x6
               	madd	x1, x5, x2, x1
               	ldr	x5, [x4, x0, lsl #3]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w8
               	b.lt	<addr>
               	add	x0, x1, x0
               	cmp	x9, x0
               	b.ne	<addr>
               	mov	x3, #-0x2               // =-2
               	mov	x1, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	x0, [x4]
               	cmp	x0, #0x0
               	b.ge	<addr>
               	mov	x0, x1
               	mvn	x0, x0
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	adrp	x2, <page>
               	adrp	x8, <page>
               	add	x8, x8, <lo12>
               	ldrsw	x9, [x2, #0xc]
               	mov	x2, x1
               	cmp	w1, w9
               	b.ge	<addr>
               	ldr	x5, [x4, x1, lsl #3]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	ldr	x6, [x7, x1, lsl #3]
               	madd	x2, x6, x5, x2
               	ldr	x5, [x8, x1, lsl #3]
               	cmp	x5, x3
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w9
               	b.lt	<addr>
               	cmp	x0, x2
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ret
               	mov	x3, #-0x1               // =-1
               	mov	x1, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	x0, [x4]
               	cmp	x0, #0x0
               	b.ge	<addr>
               	mov	x0, x1
               	mvn	x0, x0
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	adrp	x2, <page>
               	adrp	x8, <page>
               	add	x8, x8, <lo12>
               	ldrsw	x9, [x2, #0xc]
               	mov	x2, x1
               	cmp	w1, w9
               	b.ge	<addr>
               	ldr	x5, [x4, x1, lsl #3]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	ldr	x6, [x7, x1, lsl #3]
               	madd	x2, x6, x5, x2
               	ldr	x5, [x8, x1, lsl #3]
               	cmp	x5, x3
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w9
               	b.lt	<addr>
               	cmp	x0, x2
               	b.ne	<addr>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x0, [x3]
               	cmp	x0, #0x0
               	b.ge	<addr>
               	mov	x0, x1
               	mvn	x0, x0
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x2, <page>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldrsw	x8, [x2, #0xc]
               	mov	x2, x1
               	cmp	w1, w8
               	b.ge	<addr>
               	ldr	x4, [x3, x1, lsl #3]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	ldr	x5, [x6, x1, lsl #3]
               	madd	x2, x5, x4, x2
               	ldr	x4, [x7, x1, lsl #3]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w8
               	b.lt	<addr>
               	cmp	x0, x2
               	b.ne	<addr>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x0, [x3]
               	cmp	x0, #0x0
               	b.ge	<addr>
               	mov	x0, x1
               	mvn	x0, x0
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x2, <page>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldrsw	x8, [x2, #0xc]
               	mov	x2, x1
               	cmp	w1, w8
               	b.ge	<addr>
               	ldr	x4, [x3, x1, lsl #3]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	ldr	x5, [x6, x1, lsl #3]
               	madd	x2, x5, x4, x2
               	ldr	x4, [x7, x1, lsl #3]
               	cmp	x4, #0x1
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w8
               	b.lt	<addr>
               	cmp	x0, x2
               	b.ne	<addr>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x0, [x3]
               	cmp	x0, #0x0
               	b.ge	<addr>
               	mov	x0, x1
               	mvn	x0, x0
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x2, <page>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldrsw	x8, [x2, #0xc]
               	mov	x2, x1
               	cmp	w1, w8
               	b.ge	<addr>
               	ldr	x4, [x3, x1, lsl #3]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	ldr	x5, [x6, x1, lsl #3]
               	madd	x2, x5, x4, x2
               	ldr	x4, [x7, x1, lsl #3]
               	cmp	x4, #0x2
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w8
               	b.lt	<addr>
               	cmp	x0, x2
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	mov	x1, #-0x2               // =-2
               	mov	x3, #0x3                // =3
               	mov	x4, #0x4                // =4
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	str	x0, [x2]
               	str	x1, [x2, #0x8]
               	str	x3, [x2, #0x10]
               	str	x4, [x2, #0x18]
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x0, [x4, #0x8]
               	str	x0, [x4, #0x10]
               	str	x0, [x4, #0x18]
               	mov	x1, #0x0                // =0
               	ldr	x0, [x2]
               	cmp	x0, #0x0
               	b.ge	<addr>
               	mov	x0, x1
               	mvn	x0, x0
               	adrp	x8, <addr>
               	add	x8, x8, <lo12>
               	adrp	x6, <page>
               	ldrsw	x9, [x6, #0xc]
               	mov	x3, x1
               	cmp	w1, w9
               	b.ge	<addr>
               	ldr	x5, [x2, x1, lsl #3]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	ldr	x7, [x8, x1, lsl #3]
               	madd	x3, x7, x5, x3
               	ldr	x5, [x4, x1, lsl #3]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w9
               	b.lt	<addr>
               	cmp	x0, x3
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ret
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x1, [x3]
               	lsl	x1, x1, #1
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	x2, [x4]
               	cmp	x2, #0x0
               	b.ge	<addr>
               	mov	x2, x0
               	add	x8, x1, x2
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	ldrsw	x6, [x6, #0xc]
               	mov	x1, x0
               	cmp	w0, w6
               	b.ge	<addr>
               	ldr	x2, [x3, x0, lsl #3]
               	cmp	w0, #0x3
               	mov	x17, #0x3               // =3
               	csel	x5, x0, x17, lt
               	ldr	x5, [x7, x5, lsl #3]
               	mul	x2, x2, x5
               	add	x1, x1, x2, lsl #1
               	ldr	x2, [x4, x0, lsl #3]
               	cmp	x2, #0x0
               	b.lt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w6
               	b.lt	<addr>
               	add	x0, x1, x0
               	cmp	x8, x0
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ret
               	mov	x1, #-0x1               // =-1
               	mov	x0, #0x2                // =2
               	mov	x3, #0x3                // =3
               	mov	x4, #0x4                // =4
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	str	x1, [x2]
               	str	x0, [x2, #0x8]
               	str	x3, [x2, #0x10]
               	str	x4, [x2, #0x18]
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x0, #0x1                // =1
               	str	x0, [x4]
               	str	x0, [x4, #0x8]
               	str	x1, [x4, #0x10]
               	str	x0, [x4, #0x18]
               	mov	x1, #0x0                // =0
               	ldr	x0, [x2]
               	cmp	x0, #0x0
               	b.ge	<addr>
               	mov	x0, x1
               	mvn	x0, x0
               	adrp	x8, <addr>
               	add	x8, x8, <lo12>
               	adrp	x6, <page>
               	ldrsw	x9, [x6, #0xc]
               	mov	x3, x1
               	cmp	w1, w9
               	b.ge	<addr>
               	ldr	x5, [x2, x1, lsl #3]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	ldr	x7, [x8, x1, lsl #3]
               	madd	x3, x7, x5, x3
               	ldr	x5, [x4, x1, lsl #3]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w9
               	b.lt	<addr>
               	cmp	x0, x3
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ret
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x1, [x3]
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	x2, [x4]
               	cmp	x2, #0x0
               	b.ge	<addr>
               	mov	x2, x0
               	add	x8, x1, x2
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	ldrsw	x6, [x6, #0xc]
               	mov	x1, x0
               	cmp	w0, w6
               	b.ge	<addr>
               	ldr	x2, [x3, x0, lsl #3]
               	cmp	w0, #0x3
               	mov	x17, #0x3               // =3
               	csel	x5, x0, x17, lt
               	ldr	x5, [x7, x5, lsl #3]
               	madd	x1, x2, x5, x1
               	ldr	x2, [x4, x0, lsl #3]
               	cmp	x2, #0x0
               	b.lt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w6
               	b.lt	<addr>
               	add	x0, x1, x0
               	cmp	x8, x0
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ret
               	mov	x1, #0x1                // =1
               	mov	x5, #0x2                // =2
               	mov	x6, #0x3                // =3
               	mov	x4, #0x4                // =4
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x1, [x0]
               	str	x5, [x0, #0x8]
               	str	x6, [x0, #0x10]
               	str	x4, [x0, #0x18]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	str	x1, [x3]
               	str	x1, [x3, #0x8]
               	str	x1, [x3, #0x10]
               	str	x1, [x3, #0x18]
               	mov	x2, #0x0                // =0
               	ldr	x1, [x0]
               	lsl	x1, x1, #1
               	ldr	x7, [x0, #0x8]
               	mov	x17, #0xa               // =10
               	mul	x7, x7, x17
               	add	x1, x1, x7, lsl #1
               	ldr	x7, [x0, #0x10]
               	mov	x17, #0x64              // =100
               	mul	x7, x7, x17
               	add	x1, x1, x7, lsl #1
               	ldr	x7, [x3, #0x10]
               	cmp	x7, #0x0
               	b.ge	<addr>
               	mov	x4, x5
               	add	x1, x1, x4
               	mov	x17, #0x21c6            // =8646
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ret
               	mov	x4, #-0x2               // =-2
               	ldr	x1, [x0]
               	cmp	x1, #0x0
               	b.ge	<addr>
               	mvn	x1, x2
               	mov	x17, #0x10e1            // =4321
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	ret
               	mov	x0, #0x0                // =0
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x1, x0
               	ldr	x3, [x2, x0, lsl #3]
               	add	x1, x1, x3
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.le	<addr>
               	lsl	x0, x1, #1
               	cmp	x0, #0x8ae
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	ret
               	mov	x0, #0x0                // =0
               	ret
               	ldr	x2, [x3]
               	cmp	x2, x4
               	b.lt	<addr>
               	ldr	x0, [x0, #0x8]
               	cmp	x0, #0x0
               	b.ge	<addr>
               	mov	x2, x1
               	b	<addr>
               	mov	x17, #0xa               // =10
               	mul	x0, x0, x17
               	add	x2, x1, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0, #0x8]
               	cmp	x1, x4
               	b.ge	<addr>
               	mov	x1, x2
               	b	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x3, [x1, #0x10]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x3, x3, x17
               	add	x2, x2, x3
               	ldr	x3, [x0, #0x10]
               	cmp	x3, x4
               	b.ge	<addr>
               	mov	x1, x2
               	b	<addr>
               	ldr	x1, [x1, #0x18]
               	cmp	x1, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x1, x1, x17
               	add	x1, x2, x1
               	ldr	x0, [x0, #0x18]
               	cmp	x0, x4
               	b	<addr>
               	ldr	x5, [x0, #0x18]
               	mov	x17, #0x3e8             // =1000
               	mul	x5, x5, x17
               	add	x1, x1, x5, lsl #1
               	ldr	x5, [x3, #0x18]
               	cmp	x5, #0x0
               	b.ge	<addr>
               	mov	x4, x6
               	b	<addr>
               	mov	x2, #0x1                // =1
               	ldr	x5, [x3, #0x8]
               	mov	x17, #0xa               // =10
               	mul	x5, x5, x17
               	add	x1, x1, x5
               	ldr	x5, [x4, #0x8]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x2, #0x2                // =2
               	ldr	x5, [x3, #0x10]
               	mov	x17, #0x64              // =100
               	mul	x5, x5, x17
               	add	x1, x1, x5
               	ldr	x5, [x4, #0x10]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x2, #0x3                // =3
               	ldr	x5, [x3, #0x18]
               	mov	x17, #0x3e8             // =1000
               	mul	x5, x5, x17
               	add	x1, x1, x5
               	ldr	x5, [x4, #0x18]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x2, #0x4                // =4
               	b	<addr>
               	mvn	x3, x3
               	b	<addr>
               	ldr	x3, [x2, #0x8]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	mov	x17, #0xa               // =10
               	mul	x3, x3, x17
               	add	x0, x0, x3
               	ldr	x3, [x2, #0x10]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x3, x3, x17
               	add	x0, x0, x3
               	ldr	x3, [x4, #0x10]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	ldr	x3, [x2, #0x18]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x3, x3, x17
               	add	x0, x0, x3
               	ldr	x3, [x4, #0x18]
               	cmp	x3, #0x0
               	b	<addr>
               	mov	x2, #0x1                // =1
               	ldr	x5, [x3, #0x8]
               	mov	x17, #0xa               // =10
               	mul	x5, x5, x17
               	add	x1, x1, x5, lsl #1
               	ldr	x5, [x4, #0x8]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x2, #0x2                // =2
               	ldr	x5, [x3, #0x10]
               	mov	x17, #0x64              // =100
               	mul	x5, x5, x17
               	add	x1, x1, x5, lsl #1
               	ldr	x5, [x4, #0x10]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x2, #0x3                // =3
               	ldr	x5, [x3, #0x18]
               	mov	x17, #0x3e8             // =1000
               	mul	x5, x5, x17
               	add	x1, x1, x5, lsl #1
               	ldr	x5, [x4, #0x18]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x2, #0x4                // =4
               	b	<addr>
               	mvn	x3, x3
               	b	<addr>
               	ldr	x3, [x2, #0x8]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	mov	x17, #0xa               // =10
               	mul	x3, x3, x17
               	add	x0, x0, x3
               	ldr	x3, [x2, #0x10]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x3, x3, x17
               	add	x0, x0, x3
               	ldr	x3, [x4, #0x10]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	ldr	x3, [x2, #0x18]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x3, x3, x17
               	add	x0, x0, x3
               	ldr	x3, [x4, #0x18]
               	cmp	x3, #0x0
               	b	<addr>
               	mvn	x2, x2
               	b	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x4, [x2]
               	cmp	x4, #0x2
               	b.lt	<addr>
               	ldr	x4, [x3, #0x8]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0xa               // =10
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x4, [x2, #0x8]
               	cmp	x4, #0x2
               	b.lt	<addr>
               	ldr	x4, [x3, #0x10]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x4, [x2, #0x10]
               	cmp	x4, #0x2
               	b.lt	<addr>
               	ldr	x4, [x3, #0x18]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x2, [x2, #0x18]
               	cmp	x2, #0x2
               	b	<addr>
               	mvn	x2, x2
               	b	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x4, [x2]
               	cmp	x4, #0x1
               	b.lt	<addr>
               	ldr	x4, [x3, #0x8]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0xa               // =10
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x4, [x2, #0x8]
               	cmp	x4, #0x1
               	b.lt	<addr>
               	ldr	x4, [x3, #0x10]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x4, [x2, #0x10]
               	cmp	x4, #0x1
               	b.lt	<addr>
               	ldr	x4, [x3, #0x18]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x2, [x2, #0x18]
               	cmp	x2, #0x1
               	b	<addr>
               	mvn	x2, x2
               	b	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x4, [x2]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	ldr	x4, [x3, #0x8]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0xa               // =10
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x4, [x2, #0x8]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	ldr	x4, [x3, #0x10]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x4, [x2, #0x10]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	ldr	x4, [x3, #0x18]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x2, [x2, #0x18]
               	cmp	x2, #0x0
               	b	<addr>
               	mvn	x2, x2
               	b	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x5, [x2]
               	cmp	x5, x3
               	b.lt	<addr>
               	ldr	x5, [x4, #0x8]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x17, #0xa               // =10
               	mul	x5, x5, x17
               	add	x0, x0, x5
               	ldr	x5, [x2, #0x8]
               	cmp	x5, x3
               	b.lt	<addr>
               	ldr	x5, [x4, #0x10]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x5, x5, x17
               	add	x0, x0, x5
               	ldr	x5, [x2, #0x10]
               	cmp	x5, x3
               	b.lt	<addr>
               	ldr	x5, [x4, #0x18]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x5, x5, x17
               	add	x0, x0, x5
               	ldr	x2, [x2, #0x18]
               	cmp	x2, x3
               	b	<addr>
               	mvn	x2, x2
               	b	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x5, [x2]
               	cmp	x5, x3
               	b.lt	<addr>
               	ldr	x5, [x4, #0x8]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x17, #0xa               // =10
               	mul	x5, x5, x17
               	add	x0, x0, x5
               	ldr	x5, [x2, #0x8]
               	cmp	x5, x3
               	b.lt	<addr>
               	ldr	x5, [x4, #0x10]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x5, x5, x17
               	add	x0, x0, x5
               	ldr	x5, [x2, #0x10]
               	cmp	x5, x3
               	b.lt	<addr>
               	ldr	x5, [x4, #0x18]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x5, x5, x17
               	add	x0, x0, x5
               	ldr	x2, [x2, #0x18]
               	cmp	x2, x3
               	b	<addr>
               	mov	x5, #0x1                // =1
               	ldr	x7, [x3, #0x8]
               	mov	x17, #0xa               // =10
               	mul	x7, x7, x17
               	madd	x1, x7, x2, x1
               	ldr	x7, [x4, #0x8]
               	cmp	x7, #0x0
               	b.lt	<addr>
               	mov	x5, #0x2                // =2
               	ldr	x7, [x3, #0x10]
               	mov	x17, #0x64              // =100
               	mul	x7, x7, x17
               	madd	x1, x7, x2, x1
               	ldr	x7, [x4, #0x10]
               	cmp	x7, #0x0
               	b.lt	<addr>
               	ldr	x5, [x3, #0x18]
               	mov	x17, #0x3e8             // =1000
               	mul	x5, x5, x17
               	madd	x1, x5, x2, x1
               	ldr	x5, [x4, #0x18]
               	cmp	x5, #0x0
               	b.ge	<addr>
               	mov	x5, x2
               	b	<addr>
               	mov	x5, #0x4                // =4
               	b	<addr>
               	mov	x2, #0x1                // =1
               	ldr	x5, [x3, #0x8]
               	mov	x17, #0xa               // =10
               	mul	x5, x5, x17
               	add	x1, x1, x5, lsl #1
               	ldr	x5, [x4, #0x8]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x2, #0x2                // =2
               	ldr	x5, [x3, #0x10]
               	mov	x17, #0x64              // =100
               	mul	x5, x5, x17
               	add	x1, x1, x5, lsl #1
               	ldr	x5, [x4, #0x10]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x2, #0x3                // =3
               	ldr	x5, [x3, #0x18]
               	mov	x17, #0x3e8             // =1000
               	mul	x5, x5, x17
               	add	x1, x1, x5, lsl #1
               	ldr	x5, [x4, #0x18]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x2, #0x4                // =4
               	b	<addr>
               	mvn	x2, x2
               	b	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x4, [x2]
               	cmp	x4, #0x2
               	b.lt	<addr>
               	ldr	x4, [x3, #0x8]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0xa               // =10
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x4, [x2, #0x8]
               	cmp	x4, #0x2
               	b.lt	<addr>
               	ldr	x4, [x3, #0x10]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x4, [x2, #0x10]
               	cmp	x4, #0x2
               	b.lt	<addr>
               	ldr	x4, [x3, #0x18]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x2, [x2, #0x18]
               	cmp	x2, #0x2
               	b	<addr>
               	mvn	x2, x2
               	b	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x4, [x2]
               	cmp	x4, #0x1
               	b.lt	<addr>
               	ldr	x4, [x3, #0x8]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0xa               // =10
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x4, [x2, #0x8]
               	cmp	x4, #0x1
               	b.lt	<addr>
               	ldr	x4, [x3, #0x10]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x4, [x2, #0x10]
               	cmp	x4, #0x1
               	b.lt	<addr>
               	ldr	x4, [x3, #0x18]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x4, x4, x17
               	add	x0, x0, x4
               	ldr	x2, [x2, #0x18]
               	cmp	x2, #0x1
               	b	<addr>
               	mvn	x2, x2
               	b	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x4, [x2]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	ldr	x4, [x3, #0x8]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0xa               // =10
               	mul	x4, x4, x17
               	add	x1, x1, x4
               	ldr	x4, [x2, #0x8]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	ldr	x4, [x3, #0x10]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x4, x4, x17
               	add	x1, x1, x4
               	ldr	x4, [x2, #0x10]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	ldr	x4, [x3, #0x18]
               	cmp	x4, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x4, x4, x17
               	add	x1, x1, x4
               	ldr	x2, [x2, #0x18]
               	cmp	x2, #0x0
               	b	<addr>
               	mvn	x2, x2
               	b	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x5, [x2]
               	cmp	x5, x4
               	b.lt	<addr>
               	ldr	x5, [x3, #0x8]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x17, #0xa               // =10
               	mul	x5, x5, x17
               	add	x1, x1, x5
               	ldr	x5, [x2, #0x8]
               	cmp	x5, x4
               	b.lt	<addr>
               	ldr	x5, [x3, #0x10]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x5, x5, x17
               	add	x1, x1, x5
               	ldr	x5, [x2, #0x10]
               	cmp	x5, x4
               	b.lt	<addr>
               	ldr	x5, [x3, #0x18]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x5, x5, x17
               	add	x1, x1, x5
               	ldr	x2, [x2, #0x18]
               	cmp	x2, x4
               	b	<addr>
               	mvn	x2, x2
               	b	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x3, [x2]
               	cmp	x3, x5
               	b.lt	<addr>
               	ldr	x3, [x4, #0x8]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	mov	x17, #0xa               // =10
               	mul	x3, x3, x17
               	add	x1, x1, x3
               	ldr	x3, [x2, #0x8]
               	cmp	x3, x5
               	b.lt	<addr>
               	ldr	x3, [x4, #0x10]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	mov	x17, #0x64              // =100
               	mul	x3, x3, x17
               	add	x1, x1, x3
               	ldr	x3, [x2, #0x10]
               	cmp	x3, x5
               	b.lt	<addr>
               	ldr	x3, [x4, #0x18]
               	cmp	x3, #0x0
               	b.lt	<addr>
               	mov	x17, #0x3e8             // =1000
               	mul	x3, x3, x17
               	add	x1, x1, x3
               	ldr	x2, [x2, #0x18]
               	cmp	x2, x5
               	b	<addr>
               	mov	x5, #0x1                // =1
               	ldr	x6, [x3, #0x8]
               	mov	x17, #0xa               // =10
               	mul	x6, x6, x17
               	madd	x2, x6, x1, x2
               	ldr	x6, [x4, #0x8]
               	cmp	x6, #0x0
               	b.lt	<addr>
               	mov	x5, #0x2                // =2
               	ldr	x6, [x3, #0x10]
               	mov	x17, #0x64              // =100
               	mul	x6, x6, x17
               	madd	x2, x6, x1, x2
               	ldr	x6, [x4, #0x10]
               	cmp	x6, #0x0
               	b.lt	<addr>
               	ldr	x5, [x3, #0x18]
               	mov	x17, #0x3e8             // =1000
               	mul	x5, x5, x17
               	madd	x2, x5, x1, x2
               	ldr	x5, [x4, #0x18]
               	cmp	x5, #0x0
               	b.ge	<addr>
               	mov	x5, x1
               	b	<addr>
               	mov	x5, #0x4                // =4
               	b	<addr>
               	mov	x4, #0x1                // =1
               	ldr	x5, [x2, #0x8]
               	mov	x17, #0xa               // =10
               	mul	x5, x5, x17
               	add	x1, x1, x5, lsl #1
               	ldr	x5, [x3, #0x8]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x4, #0x2                // =2
               	ldr	x5, [x2, #0x10]
               	mov	x17, #0x64              // =100
               	mul	x5, x5, x17
               	add	x1, x1, x5, lsl #1
               	ldr	x5, [x3, #0x10]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x4, #0x3                // =3
               	ldr	x5, [x2, #0x18]
               	mov	x17, #0x3e8             // =1000
               	mul	x5, x5, x17
               	add	x1, x1, x5, lsl #1
               	ldr	x5, [x3, #0x18]
               	cmp	x5, #0x0
               	b.lt	<addr>
               	mov	x4, #0x4                // =4
               	b	<addr>
