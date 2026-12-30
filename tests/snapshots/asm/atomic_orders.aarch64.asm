
atomic_orders.aarch64:	file format elf64-littleaarch64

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

<llong_ops>:
               	adrp	x3, <page>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #-0xf200            // =-61952
               	movk	x0, #0xd5fa, lsl #16
               	movk	x0, #0xfffe, lsl #32
               	str	x0, [x1]
               	mov	x4, #0x3                // =3
               	ldadd	x4, x2, [x1]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x2, x17
               	b.ne	<addr>
               	ldr	x1, [x1]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	x0, [x1]
               	neg	x16, x4
               	ldadd	x16, x2, [x1]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x2, x17
               	b.ne	<addr>
               	ldr	x1, [x1]
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	str	x0, [x2]
               	mov	x1, #0x6                // =6
               	mvn	x16, x1
               	ldclr	x16, x5, [x2]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	ldr	x2, [x2]
               	cbz	x2, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	str	x0, [x2]
               	ldset	x1, x5, [x2]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	ldr	x2, [x2]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x2, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	str	x0, [x2]
               	ldeor	x1, x5, [x2]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	ldr	x2, [x2]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x2, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	mov	x2, #0x9                // =9
               	swp	x2, x6, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x6, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	cmp	x5, #0x9
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldadd	x4, x6, [x5]
               	add	x6, x6, #0x3
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x6, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	neg	x16, x4
               	ldadd	x16, x6, [x5]
               	sub	x6, x6, #0x3
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x6, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	mvn	x16, x1
               	ldclr	x16, x6, [x5]
               	and	x6, x6, x1
               	cbnz	w6, <addr>
               	ldr	x5, [x5]
               	cbz	x5, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldset	x1, x6, [x5]
               	orr	x6, x6, x1
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x6, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldeor	x1, x6, [x5]
               	eor	x6, x6, x1
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x6, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	stadd	x4, [x5]
               	mov	x6, #0x1                // =1
               	neg	x16, x6
               	stadd	x16, [x5]
               	ldr	x7, [x5]
               	mov	x17, #-0xf1fe           // =-61950
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x7, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	mov	x7, #0xe                // =14
               	mvn	x16, x7
               	stclr	x16, [x5]
               	stset	x6, [x5]
               	steor	x4, [x5]
               	ldr	x8, [x5]
               	cmp	x8, #0x2
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	mov	x8, #0x5                // =5
               	swp	x8, xzr, [x5]
               	ldr	x9, [x5]
               	cmp	x9, #0x5
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	ldadda	x4, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	neg	x16, x4
               	ldadda	x16, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	mvn	x16, x1
               	ldclra	x16, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	cbz	x5, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldseta	x1, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldeora	x1, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	swpa	x2, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	cmp	x5, #0x9
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldadda	x4, x9, [x5]
               	add	x9, x9, #0x3
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	neg	x16, x4
               	ldadda	x16, x9, [x5]
               	sub	x9, x9, #0x3
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	mvn	x16, x1
               	ldclra	x16, x9, [x5]
               	and	x9, x9, x1
               	cbnz	w9, <addr>
               	ldr	x5, [x5]
               	cbz	x5, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldseta	x1, x9, [x5]
               	orr	x9, x9, x1
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldeora	x1, x9, [x5]
               	eor	x9, x9, x1
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldadda	x4, x16, [x5]
               	neg	x16, x6
               	ldadda	x16, x17, [x5]
               	ldr	x9, [x5]
               	mov	x17, #-0xf1fe           // =-61950
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	mvn	x16, x7
               	ldclra	x16, x17, [x5]
               	ldseta	x6, x16, [x5]
               	ldeora	x4, x16, [x5]
               	ldr	x9, [x5]
               	cmp	x9, #0x2
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	swpa	x8, x16, [x5]
               	ldr	x9, [x5]
               	cmp	x9, #0x5
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	ldadda	x4, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	neg	x16, x4
               	ldadda	x16, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	mvn	x16, x1
               	ldclra	x16, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	cbz	x5, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldseta	x1, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldeora	x1, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	swpa	x2, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	cmp	x5, #0x9
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldadda	x4, x9, [x5]
               	add	x9, x9, #0x3
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	neg	x16, x4
               	ldadda	x16, x9, [x5]
               	sub	x9, x9, #0x3
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	mvn	x16, x1
               	ldclra	x16, x9, [x5]
               	and	x9, x9, x1
               	cbnz	w9, <addr>
               	ldr	x5, [x5]
               	cbz	x5, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldseta	x1, x9, [x5]
               	orr	x9, x9, x1
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldeora	x1, x9, [x5]
               	eor	x9, x9, x1
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldadda	x4, x16, [x5]
               	neg	x16, x6
               	ldadda	x16, x17, [x5]
               	ldr	x9, [x5]
               	mov	x17, #-0xf1fe           // =-61950
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	mvn	x16, x7
               	ldclra	x16, x17, [x5]
               	ldseta	x6, x16, [x5]
               	ldeora	x4, x16, [x5]
               	ldr	x9, [x5]
               	cmp	x9, #0x2
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	swpa	x8, x16, [x5]
               	ldr	x9, [x5]
               	cmp	x9, #0x5
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	ldaddl	x4, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	neg	x16, x4
               	ldaddl	x16, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	mvn	x16, x1
               	ldclrl	x16, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	cbz	x5, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldsetl	x1, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldeorl	x1, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	swpl	x2, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	cmp	x5, #0x9
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldaddl	x4, x9, [x5]
               	add	x9, x9, #0x3
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	neg	x16, x4
               	ldaddl	x16, x9, [x5]
               	sub	x9, x9, #0x3
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	mvn	x16, x1
               	ldclrl	x16, x9, [x5]
               	and	x9, x9, x1
               	cbnz	w9, <addr>
               	ldr	x5, [x5]
               	cbz	x5, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldsetl	x1, x9, [x5]
               	orr	x9, x9, x1
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldeorl	x1, x9, [x5]
               	eor	x9, x9, x1
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	staddl	x4, [x5]
               	neg	x16, x6
               	staddl	x16, [x5]
               	ldr	x9, [x5]
               	mov	x17, #-0xf1fe           // =-61950
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	mvn	x16, x7
               	stclrl	x16, [x5]
               	stsetl	x6, [x5]
               	steorl	x4, [x5]
               	ldr	x9, [x5]
               	cmp	x9, #0x2
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	swpl	x8, xzr, [x5]
               	ldr	x9, [x5]
               	cmp	x9, #0x5
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	ldaddal	x4, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	neg	x16, x4
               	ldaddal	x16, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	mvn	x16, x1
               	ldclral	x16, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	cbz	x5, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldsetal	x1, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldeoral	x1, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	swpal	x2, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	cmp	x5, #0x9
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldaddal	x4, x9, [x5]
               	add	x9, x9, #0x3
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	neg	x16, x4
               	ldaddal	x16, x9, [x5]
               	sub	x9, x9, #0x3
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	mvn	x16, x1
               	ldclral	x16, x9, [x5]
               	and	x9, x9, x1
               	cbnz	w9, <addr>
               	ldr	x5, [x5]
               	cbz	x5, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldsetal	x1, x9, [x5]
               	orr	x9, x9, x1
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldeoral	x1, x9, [x5]
               	eor	x9, x9, x1
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldaddal	x4, x16, [x5]
               	neg	x16, x6
               	ldaddal	x16, x17, [x5]
               	ldr	x9, [x5]
               	mov	x17, #-0xf1fe           // =-61950
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	mvn	x16, x7
               	ldclral	x16, x17, [x5]
               	ldsetal	x6, x16, [x5]
               	ldeoral	x4, x16, [x5]
               	ldr	x9, [x5]
               	cmp	x9, #0x2
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	swpal	x8, x16, [x5]
               	ldr	x9, [x5]
               	cmp	x9, #0x5
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	ldaddal	x4, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	neg	x16, x4
               	ldaddal	x16, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	mvn	x16, x1
               	ldclral	x16, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	cbz	x5, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldsetal	x1, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldeoral	x1, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	swpal	x2, x9, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	cmp	x5, #0x9
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldaddal	x4, x9, [x5]
               	add	x9, x9, #0x3
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	neg	x16, x4
               	ldaddal	x16, x9, [x5]
               	sub	x9, x9, #0x3
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf203           // =-61955
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	mvn	x16, x1
               	ldclral	x16, x9, [x5]
               	and	x9, x9, x1
               	cbnz	w9, <addr>
               	ldr	x5, [x5]
               	cbz	x5, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldsetal	x1, x9, [x5]
               	orr	x9, x9, x1
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x9, x17
               	b.ne	<addr>
               	ldr	x5, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldeoral	x1, x9, [x5]
               	eor	x1, x9, x1
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x1, x17
               	b.ne	<addr>
               	ldr	x1, [x5]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x0, [x5]
               	ldaddal	x4, x16, [x5]
               	neg	x16, x6
               	ldaddal	x16, x17, [x5]
               	ldr	x1, [x5]
               	mov	x17, #-0xf1fe           // =-61950
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	mvn	x16, x7
               	ldclral	x16, x17, [x5]
               	ldsetal	x6, x16, [x5]
               	ldeoral	x4, x16, [x5]
               	ldr	x1, [x5]
               	cmp	x1, #0x2
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	swpal	x8, x16, [x5]
               	ldr	x1, [x5]
               	cmp	x1, #0x5
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x0, [x5]
               	mov	x1, x0
               	cas	x1, x2, [x5]
               	cmp	x1, x0
               	b.ne	<addr>
               	ldr	x1, [x5]
               	cmp	x1, #0x9
               	b.ne	<addr>
               	str	x0, [x5]
               	mov	x1, #-0xf1ff            // =-61951
               	movk	x1, #0xd5fa, lsl #16
               	movk	x1, #0xfffe, lsl #32
               	mov	x4, x1
               	cas	x4, x2, [x5]
               	cmp	x4, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x5, [x5]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x1
               	cas	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x0, [x3, #0x38]
               	mov	x5, x0
               	cas	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x4, [x4]
               	cmp	x4, #0x9
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x1, [x3, #0x38]
               	mov	x5, x1
               	cas	x5, x2, [x4]
               	cmp	x5, x1
               	cset	x6, eq
               	cbz	x6, <addr>
               	cbnz	w6, <addr>
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x0
               	casa	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x5, [x4]
               	cmp	x5, #0x9
               	b.ne	<addr>
               	str	x0, [x4]
               	mov	x5, x1
               	casa	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x1
               	casa	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x0, [x3, #0x38]
               	mov	x5, x0
               	casa	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x4, [x4]
               	cmp	x4, #0x9
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x1, [x3, #0x38]
               	mov	x5, x1
               	casa	x5, x2, [x4]
               	cmp	x5, x1
               	cset	x6, eq
               	cbz	x6, <addr>
               	cbnz	w6, <addr>
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x0
               	casa	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x5, [x4]
               	cmp	x5, #0x9
               	b.ne	<addr>
               	str	x0, [x4]
               	mov	x5, x1
               	casa	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x1
               	casa	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x0, [x3, #0x38]
               	mov	x5, x0
               	casa	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x4, [x4]
               	cmp	x4, #0x9
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x1, [x3, #0x38]
               	mov	x5, x1
               	casa	x5, x2, [x4]
               	cmp	x5, x1
               	cset	x6, eq
               	cbz	x6, <addr>
               	cbnz	w6, <addr>
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x0
               	casl	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x5, [x4]
               	cmp	x5, #0x9
               	b.ne	<addr>
               	str	x0, [x4]
               	mov	x5, x1
               	casl	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x1
               	casl	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x0, [x3, #0x38]
               	mov	x5, x0
               	casl	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x4, [x4]
               	cmp	x4, #0x9
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x1, [x3, #0x38]
               	mov	x5, x1
               	casl	x5, x2, [x4]
               	cmp	x5, x1
               	cset	x6, eq
               	cbz	x6, <addr>
               	cbnz	w6, <addr>
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x0
               	casal	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x5, [x4]
               	cmp	x5, #0x9
               	b.ne	<addr>
               	str	x0, [x4]
               	mov	x5, x1
               	casal	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x1
               	casal	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x0, [x3, #0x38]
               	mov	x5, x0
               	casal	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x4, [x4]
               	cmp	x4, #0x9
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x1, [x3, #0x38]
               	mov	x5, x1
               	casal	x5, x2, [x4]
               	cmp	x5, x1
               	cset	x6, eq
               	cbz	x6, <addr>
               	cbnz	w6, <addr>
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x0
               	casal	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x5, [x4]
               	cmp	x5, #0x9
               	b.ne	<addr>
               	str	x0, [x4]
               	mov	x5, x1
               	casal	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x1
               	casal	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x0, [x3, #0x38]
               	mov	x5, x0
               	casal	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x4, [x4]
               	cmp	x4, #0x9
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x1, [x3, #0x38]
               	mov	x5, x1
               	casal	x5, x2, [x4]
               	cmp	x5, x1
               	cset	x6, eq
               	cbz	x6, <addr>
               	cbnz	w6, <addr>
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x0
               	casal	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x5, [x4]
               	cmp	x5, #0x9
               	b.ne	<addr>
               	str	x0, [x4]
               	mov	x5, x1
               	casal	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	mov	x5, x1
               	casal	x5, x2, [x4]
               	cmp	x5, x1
               	b.ne	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x5, x17
               	b.ne	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x0, [x3, #0x38]
               	mov	x5, x0
               	casal	x5, x2, [x4]
               	cmp	x5, x0
               	b.ne	<addr>
               	ldr	x4, [x4]
               	cmp	x4, #0x9
               	b.ne	<addr>
               	ldr	x4, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x0, [x4]
               	str	x1, [x3, #0x38]
               	mov	x5, x1
               	casal	x5, x2, [x4]
               	cmp	x5, x1
               	cset	x6, eq
               	cbz	x6, <addr>
               	cbnz	w6, <addr>
               	ldr	x4, [x4]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	ldr	x3, [x3, #0x38]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x3, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	str	x0, [x3]
               	ldr	x4, [x3]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	stlr	x1, [x3]
               	ldapr	x1, [x3]
               	mov	x17, #-0xf1ff           // =-61951
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ldapr	x1, [x3]
               	mov	x17, #-0xf1ff           // =-61951
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	stlr	x0, [x3]
               	ldar	x1, [x3]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	mov	x1, #0x3                // =3
               	ldaddal	x1, x4, [x3]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x4, x17
               	b.ne	<addr>
               	ldr	x3, [x3]
               	mov	x17, #-0xf1fd           // =-61949
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x3, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	neg	x16, x1
               	ldaddal	x16, x1, [x3]
               	sub	x1, x1, #0x3
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x1, x17
               	b.ne	<addr>
               	ldr	x1, [x3]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x3, #0x6                // =6
               	ldeoral	x3, x3, [x1]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x3, x17
               	b.ne	<addr>
               	ldr	x1, [x1]
               	mov	x17, #-0xf1fa           // =-61946
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	x0, [x1]
               	mov	x3, x0
               	casal	x3, x2, [x1]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x3, x17
               	b.ne	<addr>
               	ldr	x1, [x1]
               	cmp	x1, #0x9
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x3, #0x8                // =8
               	mov	x4, x0
               	casal	x4, x3, [x1]
               	cmp	x4, #0x9
               	b.ne	<addr>
               	ldr	x1, [x1]
               	cmp	x1, #0x9
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x4, x2
               	casal	x4, x0, [x1]
               	cmp	x4, #0x9
               	b.ne	<addr>
               	ldr	x0, [x1]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, x2
               	casal	x1, x3, [x0]
               	cmp	x1, #0x9
               	b.eq	<addr>
               	ldr	x0, [x0]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x7                // =7
               	swpa	x1, x1, [x0]
               	mov	x17, #-0xf200           // =-61952
               	movk	x17, #0xd5fa, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x1, x17
               	b.ne	<addr>
               	ldr	x0, [x0]
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #0x0                // =0
               	stlr	x0, [x1]
               	ldr	x1, [x1]
               	cbz	x1, <addr>
               	mov	x0, #0x8f               // =143
               	ret
               	ret
               	str	x5, [x3, #0x38]
               	b	<addr>
               	str	x5, [x3, #0x38]
               	b	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x5, [x3, #0x38]
               	b	<addr>
               	str	x5, [x3, #0x38]
               	b	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x5, [x3, #0x38]
               	b	<addr>
               	str	x5, [x3, #0x38]
               	b	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x5, [x3, #0x38]
               	b	<addr>
               	str	x5, [x3, #0x38]
               	b	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x5, [x3, #0x38]
               	b	<addr>
               	str	x5, [x3, #0x38]
               	b	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x5, [x3, #0x38]
               	b	<addr>
               	str	x5, [x3, #0x38]
               	b	<addr>
               	mov	x0, #0x8f               // =143
               	ret
               	str	x5, [x3, #0x38]
               	b	<addr>
               	str	x5, [x3, #0x38]
               	b	<addr>
               	mov	x0, #0x8f               // =143
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x5, <page>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x3, #-0x3               // =-3
               	strb	w3, [x0]
               	mov	x2, #0x3                // =3
               	ldaddalb	w2, w1, [x0]
               	sxtb	x1, w1
               	cmn	w1, #0x3
               	b.ne	<addr>
               	ldrsb	x1, [x0]
               	cbz	w1, <addr>
               	mov	x0, #0x90               // =144
               	ldp	x29, x30, [sp], #0x10
               	ret
               	strb	w3, [x0]
               	neg	x16, x2
               	ldaddalb	w16, w1, [x0]
               	sxtb	x1, w1
               	cmn	w1, #0x3
               	b.ne	<addr>
               	ldrsb	x1, [x0]
               	cmn	w1, #0x6
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x4, #0x6                // =6
               	mvn	x16, x4
               	ldclralb	w16, w1, [x0]
               	sxtb	x1, w1
               	cmn	w1, #0x3
               	b.ne	<addr>
               	ldrsb	x1, [x0]
               	cmp	w1, #0x4
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldsetalb	w4, w1, [x0]
               	sxtb	x1, w1
               	cmn	w1, #0x3
               	b.ne	<addr>
               	ldrsb	x1, [x0]
               	cmn	w1, #0x1
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldeoralb	w4, w1, [x0]
               	sxtb	x1, w1
               	cmn	w1, #0x3
               	b.ne	<addr>
               	ldrsb	x1, [x0]
               	cmn	w1, #0x5
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x1, #0x9                // =9
               	swpalb	w1, w6, [x0]
               	sxtb	x6, w6
               	cmn	w6, #0x3
               	b.ne	<addr>
               	ldrsb	x6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldaddalb	w2, w6, [x0]
               	sxtb	x6, w6
               	add	x6, x6, #0x3
               	sxtb	x6, w6
               	cbnz	w6, <addr>
               	ldrsb	x6, [x0]
               	cbnz	w6, <addr>
               	strb	w3, [x0]
               	neg	x16, x2
               	ldaddalb	w16, w6, [x0]
               	sxtb	x6, w6
               	sub	x6, x6, #0x3
               	sxtb	x6, w6
               	cmn	w6, #0x6
               	b.ne	<addr>
               	ldrsb	x6, [x0]
               	cmn	w6, #0x6
               	b.ne	<addr>
               	strb	w3, [x0]
               	mvn	x16, x4
               	ldclralb	w16, w6, [x0]
               	sxtb	x6, w6
               	and	x6, x6, x4
               	cmp	w6, #0x4
               	b.ne	<addr>
               	ldrsb	x6, [x0]
               	cmp	w6, #0x4
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldsetalb	w4, w6, [x0]
               	sxtb	x6, w6
               	orr	x6, x6, x4
               	cmn	w6, #0x1
               	b.ne	<addr>
               	ldrsb	x6, [x0]
               	cmn	w6, #0x1
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldeoralb	w4, w6, [x0]
               	sxtb	x6, w6
               	eor	x4, x6, x4
               	cmn	w4, #0x5
               	b.ne	<addr>
               	ldrsb	x4, [x0]
               	cmn	w4, #0x5
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldaddalb	w2, w16, [x0]
               	mov	x4, #0x1                // =1
               	neg	x16, x4
               	ldaddalb	w16, w17, [x0]
               	ldrsb	x6, [x0]
               	cmn	w6, #0x1
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x6, #0xe                // =14
               	mvn	x16, x6
               	ldclralb	w16, w17, [x0]
               	ldsetalb	w4, w16, [x0]
               	ldeoralb	w2, w16, [x0]
               	ldrsb	x4, [x0]
               	cmp	w4, #0xe
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x4, #0x5                // =5
               	swpalb	w4, w16, [x0]
               	ldrsb	x4, [x0]
               	cmp	w4, #0x5
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x4, x3
               	casalb	w4, w1, [x0]
               	cmp	w4, #0xfd
               	b.ne	<addr>
               	ldrsb	x4, [x0]
               	cmp	w4, #0x9
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x4, #-0x2               // =-2
               	mov	x6, x4
               	casalb	w6, w1, [x0]
               	cmp	w6, #0xfe
               	b.eq	<addr>
               	ldrsb	x7, [x0]
               	cmn	w7, #0x3
               	b.ne	<addr>
               	sxtb	x6, w6
               	cmn	w6, #0x3
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x6, x4
               	casalb	w6, w1, [x0]
               	cmp	w6, #0xfe
               	b.eq	<addr>
               	ldrsb	x7, [x0]
               	cmn	w7, #0x3
               	b.ne	<addr>
               	sxtb	x6, w6
               	cmn	w6, #0x3
               	b.ne	<addr>
               	strb	w3, [x0]
               	strb	w3, [x5, #0x41]
               	mov	x6, x3
               	casalb	w6, w1, [x0]
               	cmp	w6, #0xfd
               	b.ne	<addr>
               	ldrsb	x6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrsb	x6, [x5, #0x41]
               	cmn	w6, #0x3
               	b.ne	<addr>
               	strb	w3, [x0]
               	strb	w4, [x5, #0x41]
               	mov	x6, x4
               	casalb	w6, w1, [x0]
               	cmp	w6, #0xfe
               	b.eq	<addr>
               	strb	w6, [x5, #0x41]
               	ldrsb	x5, [x0]
               	cmn	w5, #0x3
               	b.ne	<addr>
               	sxtb	x5, w6
               	cmn	w5, #0x3
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldrb	w5, [x0]
               	sxtb	x5, w5
               	cmn	w5, #0x3
               	b.ne	<addr>
               	stlrb	w4, [x0]
               	ldaprb	w4, [x0]
               	sxtb	x4, w4
               	cmn	w4, #0x2
               	b.ne	<addr>
               	ldaprb	w4, [x0]
               	sxtb	x4, w4
               	cmn	w4, #0x2
               	b.ne	<addr>
               	stlrb	w3, [x0]
               	ldarb	w4, [x0]
               	sxtb	x4, w4
               	cmn	w4, #0x3
               	b.ne	<addr>
               	ldaddalb	w2, w4, [x0]
               	sxtb	x4, w4
               	cmn	w4, #0x3
               	b.ne	<addr>
               	ldrsb	x4, [x0]
               	cbnz	w4, <addr>
               	neg	x16, x2
               	ldaddalb	w16, w4, [x0]
               	sxtb	x4, w4
               	sub	x4, x4, #0x3
               	sxtb	x4, w4
               	cmn	w4, #0x3
               	b.ne	<addr>
               	ldrsb	x4, [x0]
               	cmn	w4, #0x3
               	b.ne	<addr>
               	mov	x4, #0x6                // =6
               	ldeoralb	w4, w5, [x0]
               	sxtb	x5, w5
               	cmn	w5, #0x3
               	b.ne	<addr>
               	ldrsb	x5, [x0]
               	cmn	w5, #0x5
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x5, x3
               	casalb	w5, w1, [x0]
               	sxtb	x5, w5
               	cmn	w5, #0x3
               	b.ne	<addr>
               	ldrsb	x5, [x0]
               	cmp	w5, #0x9
               	b.ne	<addr>
               	mov	x5, #0x8                // =8
               	mov	x6, x3
               	casalb	w6, w5, [x0]
               	sxtb	x6, w6
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrsb	x6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	mov	x6, x1
               	casalb	w6, w3, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrsb	x3, [x0]
               	cmn	w3, #0x3
               	b.ne	<addr>
               	mov	x3, x1
               	casalb	w3, w5, [x0]
               	cmp	w3, #0x9
               	b.eq	<addr>
               	ldrsb	x3, [x0]
               	cmn	w3, #0x3
               	b.ne	<addr>
               	mov	x3, #0x7                // =7
               	swpab	w3, w3, [x0]
               	sxtb	x3, w3
               	cmn	w3, #0x3
               	b.ne	<addr>
               	ldrsb	x3, [x0]
               	cmp	w3, #0x7
               	b.ne	<addr>
               	mov	x3, #0x0                // =0
               	stlrb	w3, [x0]
               	ldrsb	x0, [x0]
               	cbnz	w0, <addr>
               	adrp	x5, <page>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x3, #0xfa               // =250
               	strb	w3, [x0]
               	ldaddab	w2, w6, [x0]
               	and	x6, x6, #0xff
               	cmp	w6, #0xfa
               	b.ne	<addr>
               	ldrb	w6, [x0]
               	cmp	w6, #0xfd
               	b.eq	<addr>
               	mov	x0, #0x91               // =145
               	b	<addr>
               	strb	w3, [x0]
               	neg	x16, x2
               	ldaddab	w16, w6, [x0]
               	and	x6, x6, #0xff
               	cmp	w6, #0xfa
               	b.ne	<addr>
               	ldrb	w6, [x0]
               	cmp	w6, #0xf7
               	b.ne	<addr>
               	strb	w3, [x0]
               	mvn	x16, x4
               	ldclrab	w16, w6, [x0]
               	and	x6, x6, #0xff
               	cmp	w6, #0xfa
               	b.ne	<addr>
               	ldrb	w6, [x0]
               	cmp	w6, #0x2
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldsetab	w4, w6, [x0]
               	and	x6, x6, #0xff
               	cmp	w6, #0xfa
               	b.ne	<addr>
               	ldrb	w6, [x0]
               	cmp	w6, #0xfe
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldeorab	w4, w6, [x0]
               	and	x6, x6, #0xff
               	cmp	w6, #0xfa
               	b.ne	<addr>
               	ldrb	w6, [x0]
               	cmp	w6, #0xfc
               	b.ne	<addr>
               	strb	w3, [x0]
               	swpab	w1, w6, [x0]
               	and	x6, x6, #0xff
               	cmp	w6, #0xfa
               	b.ne	<addr>
               	ldrb	w6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldaddab	w2, w6, [x0]
               	and	x6, x6, #0xff
               	add	x6, x6, #0x3
               	and	x6, x6, #0xff
               	cmp	w6, #0xfd
               	b.ne	<addr>
               	ldrb	w6, [x0]
               	cmp	w6, #0xfd
               	b.ne	<addr>
               	strb	w3, [x0]
               	neg	x16, x2
               	ldaddab	w16, w6, [x0]
               	and	x6, x6, #0xff
               	sub	x6, x6, #0x3
               	and	x6, x6, #0xff
               	cmp	w6, #0xf7
               	b.ne	<addr>
               	ldrb	w6, [x0]
               	cmp	w6, #0xf7
               	b.ne	<addr>
               	strb	w3, [x0]
               	mvn	x16, x4
               	ldclrab	w16, w6, [x0]
               	and	x6, x6, #0xff
               	and	x6, x6, x4
               	cmp	w6, #0x2
               	b.ne	<addr>
               	ldrb	w6, [x0]
               	cmp	w6, #0x2
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldsetab	w4, w6, [x0]
               	and	x6, x6, #0xff
               	orr	x6, x6, x4
               	cmp	w6, #0xfe
               	b.ne	<addr>
               	ldrb	w6, [x0]
               	cmp	w6, #0xfe
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldeorab	w4, w6, [x0]
               	and	x6, x6, #0xff
               	eor	x4, x6, x4
               	cmp	w4, #0xfc
               	b.ne	<addr>
               	ldrb	w4, [x0]
               	cmp	w4, #0xfc
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldaddab	w2, w16, [x0]
               	mov	x4, #0x1                // =1
               	neg	x16, x4
               	ldaddab	w16, w17, [x0]
               	ldrb	w6, [x0]
               	cmp	w6, #0xfc
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x6, #0xe                // =14
               	mvn	x16, x6
               	ldclrab	w16, w17, [x0]
               	ldsetab	w4, w16, [x0]
               	ldeorab	w2, w16, [x0]
               	ldrb	w4, [x0]
               	cmp	w4, #0x8
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x4, #0x5                // =5
               	swpab	w4, w16, [x0]
               	ldrb	w4, [x0]
               	cmp	w4, #0x5
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x4, x3
               	casab	w4, w1, [x0]
               	cmp	w4, #0xfa
               	b.ne	<addr>
               	ldrb	w4, [x0]
               	cmp	w4, #0x9
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x4, #0xfb               // =251
               	mov	x6, x4
               	casab	w6, w1, [x0]
               	cmp	w6, #0xfb
               	b.eq	<addr>
               	ldrb	w7, [x0]
               	cmp	w7, #0xfa
               	b.ne	<addr>
               	cmp	w6, #0xfa
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x6, x4
               	casab	w6, w1, [x0]
               	cmp	w6, #0xfb
               	b.eq	<addr>
               	ldrb	w7, [x0]
               	cmp	w7, #0xfa
               	b.ne	<addr>
               	cmp	w6, #0xfa
               	b.ne	<addr>
               	strb	w3, [x0]
               	strb	w3, [x5, #0x43]
               	mov	x6, x3
               	casab	w6, w1, [x0]
               	cmp	w6, #0xfa
               	b.ne	<addr>
               	ldrb	w6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrb	w6, [x5, #0x43]
               	cmp	w6, #0xfa
               	b.ne	<addr>
               	strb	w3, [x0]
               	strb	w4, [x5, #0x43]
               	mov	x6, x4
               	casab	w6, w1, [x0]
               	cmp	w6, #0xfb
               	b.eq	<addr>
               	strb	w6, [x5, #0x43]
               	ldrb	w5, [x0]
               	cmp	w5, #0xfa
               	b.ne	<addr>
               	cmp	w6, #0xfa
               	b.ne	<addr>
               	strb	w3, [x0]
               	ldrb	w5, [x0]
               	cmp	w5, #0xfa
               	b.ne	<addr>
               	stlrb	w4, [x0]
               	ldaprb	w4, [x0]
               	cmp	w4, #0xfb
               	b.ne	<addr>
               	ldaprb	w4, [x0]
               	cmp	w4, #0xfb
               	b.ne	<addr>
               	stlrb	w3, [x0]
               	ldarb	w4, [x0]
               	cmp	w4, #0xfa
               	b.ne	<addr>
               	ldaddalb	w2, w4, [x0]
               	and	x4, x4, #0xff
               	cmp	w4, #0xfa
               	b.ne	<addr>
               	ldrb	w4, [x0]
               	cmp	w4, #0xfd
               	b.ne	<addr>
               	neg	x16, x2
               	ldaddalb	w16, w4, [x0]
               	and	x4, x4, #0xff
               	sub	x4, x4, #0x3
               	and	x4, x4, #0xff
               	cmp	w4, #0xfa
               	b.ne	<addr>
               	ldrb	w4, [x0]
               	cmp	w4, #0xfa
               	b.ne	<addr>
               	mov	x4, #0x6                // =6
               	ldeoralb	w4, w5, [x0]
               	and	x5, x5, #0xff
               	cmp	w5, #0xfa
               	b.ne	<addr>
               	ldrb	w5, [x0]
               	cmp	w5, #0xfc
               	b.ne	<addr>
               	strb	w3, [x0]
               	mov	x5, x3
               	casalb	w5, w1, [x0]
               	cmp	w5, #0xfa
               	b.ne	<addr>
               	ldrb	w5, [x0]
               	cmp	w5, #0x9
               	b.ne	<addr>
               	mov	x5, #0x8                // =8
               	mov	x6, x3
               	casalb	w6, w5, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrb	w6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	mov	x6, x1
               	casalb	w6, w3, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrb	w3, [x0]
               	cmp	w3, #0xfa
               	b.ne	<addr>
               	mov	x3, x1
               	casalb	w3, w5, [x0]
               	cmp	w3, #0x9
               	b.eq	<addr>
               	ldrb	w3, [x0]
               	cmp	w3, #0xfa
               	b.ne	<addr>
               	mov	x3, #0x7                // =7
               	swpab	w3, w3, [x0]
               	and	x3, x3, #0xff
               	cmp	w3, #0xfa
               	b.ne	<addr>
               	ldrb	w3, [x0]
               	cmp	w3, #0x7
               	b.ne	<addr>
               	mov	x3, #0x0                // =0
               	stlrb	w3, [x0]
               	ldrb	w0, [x0]
               	cbnz	w0, <addr>
               	adrp	x5, <page>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x3, #-0x12c             // =-300
               	strh	w3, [x0]
               	ldaddlh	w2, w6, [x0]
               	sxth	x6, w6
               	cmn	w6, #0x12c
               	b.ne	<addr>
               	ldrsh	x6, [x0]
               	cmn	w6, #0x129
               	b.eq	<addr>
               	mov	x0, #0x92               // =146
               	b	<addr>
               	strh	w3, [x0]
               	neg	x16, x2
               	ldaddlh	w16, w6, [x0]
               	sxth	x6, w6
               	cmn	w6, #0x12c
               	b.ne	<addr>
               	ldrsh	x6, [x0]
               	cmn	w6, #0x12f
               	b.ne	<addr>
               	strh	w3, [x0]
               	mvn	x16, x4
               	ldclrlh	w16, w6, [x0]
               	sxth	x6, w6
               	cmn	w6, #0x12c
               	b.ne	<addr>
               	ldrsh	x6, [x0]
               	cmp	w6, #0x4
               	b.ne	<addr>
               	strh	w3, [x0]
               	ldsetlh	w4, w6, [x0]
               	sxth	x6, w6
               	cmn	w6, #0x12c
               	b.ne	<addr>
               	ldrsh	x6, [x0]
               	cmn	w6, #0x12a
               	b.ne	<addr>
               	strh	w3, [x0]
               	ldeorlh	w4, w6, [x0]
               	sxth	x6, w6
               	cmn	w6, #0x12c
               	b.ne	<addr>
               	ldrsh	x6, [x0]
               	cmn	w6, #0x12e
               	b.ne	<addr>
               	strh	w3, [x0]
               	swplh	w1, w6, [x0]
               	sxth	x6, w6
               	cmn	w6, #0x12c
               	b.ne	<addr>
               	ldrsh	x6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	strh	w3, [x0]
               	ldaddlh	w2, w6, [x0]
               	sxth	x6, w6
               	add	x6, x6, #0x3
               	sxth	x6, w6
               	cmn	w6, #0x129
               	b.ne	<addr>
               	ldrsh	x6, [x0]
               	cmn	w6, #0x129
               	b.ne	<addr>
               	strh	w3, [x0]
               	neg	x16, x2
               	ldaddlh	w16, w6, [x0]
               	sxth	x6, w6
               	sub	x6, x6, #0x3
               	sxth	x6, w6
               	cmn	w6, #0x12f
               	b.ne	<addr>
               	ldrsh	x6, [x0]
               	cmn	w6, #0x12f
               	b.ne	<addr>
               	strh	w3, [x0]
               	mvn	x16, x4
               	ldclrlh	w16, w6, [x0]
               	sxth	x6, w6
               	and	x6, x6, x4
               	cmp	w6, #0x4
               	b.ne	<addr>
               	ldrsh	x6, [x0]
               	cmp	w6, #0x4
               	b.ne	<addr>
               	strh	w3, [x0]
               	ldsetlh	w4, w6, [x0]
               	sxth	x6, w6
               	orr	x6, x6, x4
               	cmn	w6, #0x12a
               	b.ne	<addr>
               	ldrsh	x6, [x0]
               	cmn	w6, #0x12a
               	b.ne	<addr>
               	strh	w3, [x0]
               	ldeorlh	w4, w6, [x0]
               	sxth	x6, w6
               	eor	x4, x6, x4
               	cmn	w4, #0x12e
               	b.ne	<addr>
               	ldrsh	x4, [x0]
               	cmn	w4, #0x12e
               	b.ne	<addr>
               	strh	w3, [x0]
               	staddlh	w2, [x0]
               	mov	x4, #0x1                // =1
               	neg	x16, x4
               	staddlh	w16, [x0]
               	ldrsh	x6, [x0]
               	cmn	w6, #0x12a
               	b.ne	<addr>
               	strh	w3, [x0]
               	mov	x6, #0xe                // =14
               	mvn	x16, x6
               	stclrlh	w16, [x0]
               	stsetlh	w4, [x0]
               	steorlh	w2, [x0]
               	ldrsh	x4, [x0]
               	cmp	w4, #0x6
               	b.ne	<addr>
               	strh	w3, [x0]
               	mov	x4, #0x5                // =5
               	swplh	w4, wzr, [x0]
               	ldrsh	x4, [x0]
               	cmp	w4, #0x5
               	b.ne	<addr>
               	strh	w3, [x0]
               	mov	x4, x3
               	caslh	w4, w1, [x0]
               	mov	x17, #0xfed4            // =65236
               	cmp	w4, w17
               	b.ne	<addr>
               	ldrsh	x4, [x0]
               	cmp	w4, #0x9
               	b.ne	<addr>
               	strh	w3, [x0]
               	mov	x4, #-0x12b             // =-299
               	mov	x6, x4
               	caslh	w6, w1, [x0]
               	mov	x17, #0xfed5            // =65237
               	cmp	w6, w17
               	b.eq	<addr>
               	ldrsh	x7, [x0]
               	cmn	w7, #0x12c
               	b.ne	<addr>
               	sxth	x6, w6
               	cmn	w6, #0x12c
               	b.ne	<addr>
               	strh	w3, [x0]
               	mov	x6, x4
               	caslh	w6, w1, [x0]
               	mov	x17, #0xfed5            // =65237
               	cmp	w6, w17
               	b.eq	<addr>
               	ldrsh	x7, [x0]
               	cmn	w7, #0x12c
               	b.ne	<addr>
               	sxth	x6, w6
               	cmn	w6, #0x12c
               	b.ne	<addr>
               	strh	w3, [x0]
               	strh	w3, [x5, #0x46]
               	mov	x6, x3
               	caslh	w6, w1, [x0]
               	mov	x17, #0xfed4            // =65236
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrsh	x6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrsh	x6, [x5, #0x46]
               	cmn	w6, #0x12c
               	b.ne	<addr>
               	strh	w3, [x0]
               	strh	w4, [x5, #0x46]
               	mov	x6, x4
               	caslh	w6, w1, [x0]
               	mov	x17, #0xfed5            // =65237
               	cmp	w6, w17
               	b.eq	<addr>
               	strh	w6, [x5, #0x46]
               	ldrsh	x5, [x0]
               	cmn	w5, #0x12c
               	b.ne	<addr>
               	sxth	x5, w6
               	cmn	w5, #0x12c
               	b.ne	<addr>
               	strh	w3, [x0]
               	ldrh	w5, [x0]
               	sxth	x5, w5
               	cmn	w5, #0x12c
               	b.ne	<addr>
               	stlrh	w4, [x0]
               	ldaprh	w4, [x0]
               	sxth	x4, w4
               	cmn	w4, #0x12b
               	b.ne	<addr>
               	ldaprh	w4, [x0]
               	sxth	x4, w4
               	cmn	w4, #0x12b
               	b.ne	<addr>
               	stlrh	w3, [x0]
               	ldarh	w4, [x0]
               	sxth	x4, w4
               	cmn	w4, #0x12c
               	b.ne	<addr>
               	ldaddalh	w2, w4, [x0]
               	sxth	x4, w4
               	cmn	w4, #0x12c
               	b.ne	<addr>
               	ldrsh	x4, [x0]
               	cmn	w4, #0x129
               	b.ne	<addr>
               	neg	x16, x2
               	ldaddalh	w16, w4, [x0]
               	sxth	x4, w4
               	sub	x4, x4, #0x3
               	sxth	x4, w4
               	cmn	w4, #0x12c
               	b.ne	<addr>
               	ldrsh	x4, [x0]
               	cmn	w4, #0x12c
               	b.ne	<addr>
               	mov	x4, #0x6                // =6
               	ldeoralh	w4, w5, [x0]
               	sxth	x5, w5
               	cmn	w5, #0x12c
               	b.ne	<addr>
               	ldrsh	x5, [x0]
               	cmn	w5, #0x12e
               	b.ne	<addr>
               	strh	w3, [x0]
               	mov	x5, x3
               	casalh	w5, w1, [x0]
               	sxth	x5, w5
               	cmn	w5, #0x12c
               	b.ne	<addr>
               	ldrsh	x5, [x0]
               	cmp	w5, #0x9
               	b.ne	<addr>
               	mov	x5, #0x8                // =8
               	mov	x6, x3
               	casalh	w6, w5, [x0]
               	sxth	x6, w6
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrsh	x6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	mov	x6, x1
               	casalh	w6, w3, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrsh	x3, [x0]
               	cmn	w3, #0x12c
               	b.ne	<addr>
               	mov	x3, x1
               	casalh	w3, w5, [x0]
               	cmp	w3, #0x9
               	b.eq	<addr>
               	ldrsh	x3, [x0]
               	cmn	w3, #0x12c
               	b.ne	<addr>
               	mov	x3, #0x7                // =7
               	swpah	w3, w3, [x0]
               	sxth	x3, w3
               	cmn	w3, #0x12c
               	b.ne	<addr>
               	ldrsh	x3, [x0]
               	cmp	w3, #0x7
               	b.ne	<addr>
               	mov	x3, #0x0                // =0
               	stlrh	w3, [x0]
               	ldrsh	x0, [x0]
               	cbnz	w0, <addr>
               	adrp	x5, <page>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x3, #0xfde8             // =65000
               	strh	w3, [x0]
               	ldaddalh	w2, w6, [x0]
               	and	x6, x6, #0xffff
               	mov	x17, #0xfde8            // =65000
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrh	w6, [x0]
               	mov	x17, #0xfdeb            // =65003
               	cmp	w6, w17
               	b.eq	<addr>
               	mov	x0, #0x93               // =147
               	b	<addr>
               	strh	w3, [x0]
               	neg	x16, x2
               	ldaddalh	w16, w6, [x0]
               	and	x6, x6, #0xffff
               	mov	x17, #0xfde8            // =65000
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrh	w6, [x0]
               	mov	x17, #0xfde5            // =64997
               	cmp	w6, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	mvn	x16, x4
               	ldclralh	w16, w6, [x0]
               	and	x6, x6, #0xffff
               	mov	x17, #0xfde8            // =65000
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrh	w6, [x0]
               	cbnz	w6, <addr>
               	strh	w3, [x0]
               	ldsetalh	w4, w6, [x0]
               	and	x6, x6, #0xffff
               	mov	x17, #0xfde8            // =65000
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrh	w6, [x0]
               	mov	x17, #0xfdee            // =65006
               	cmp	w6, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	ldeoralh	w4, w6, [x0]
               	and	x6, x6, #0xffff
               	mov	x17, #0xfde8            // =65000
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrh	w6, [x0]
               	mov	x17, #0xfdee            // =65006
               	cmp	w6, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	swpalh	w1, w6, [x0]
               	and	x6, x6, #0xffff
               	mov	x17, #0xfde8            // =65000
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrh	w6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	strh	w3, [x0]
               	ldaddalh	w2, w6, [x0]
               	and	x6, x6, #0xffff
               	add	x6, x6, #0x3
               	and	x6, x6, #0xffff
               	mov	x17, #0xfdeb            // =65003
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrh	w6, [x0]
               	mov	x17, #0xfdeb            // =65003
               	cmp	w6, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	neg	x16, x2
               	ldaddalh	w16, w6, [x0]
               	and	x6, x6, #0xffff
               	sub	x6, x6, #0x3
               	and	x6, x6, #0xffff
               	mov	x17, #0xfde5            // =64997
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrh	w6, [x0]
               	mov	x17, #0xfde5            // =64997
               	cmp	w6, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	mvn	x16, x4
               	ldclralh	w16, w6, [x0]
               	and	x6, x6, #0xffff
               	and	x6, x6, x4
               	cbnz	w6, <addr>
               	ldrh	w6, [x0]
               	cbnz	w6, <addr>
               	strh	w3, [x0]
               	ldsetalh	w4, w6, [x0]
               	and	x6, x6, #0xffff
               	orr	x6, x6, x4
               	mov	x17, #0xfdee            // =65006
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrh	w6, [x0]
               	mov	x17, #0xfdee            // =65006
               	cmp	w6, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	ldeoralh	w4, w6, [x0]
               	and	x6, x6, #0xffff
               	eor	x4, x6, x4
               	mov	x17, #0xfdee            // =65006
               	cmp	w4, w17
               	b.ne	<addr>
               	ldrh	w4, [x0]
               	mov	x17, #0xfdee            // =65006
               	cmp	w4, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	ldaddalh	w2, w16, [x0]
               	mov	x4, #0x1                // =1
               	neg	x16, x4
               	ldaddalh	w16, w17, [x0]
               	ldrh	w6, [x0]
               	mov	x17, #0xfdea            // =65002
               	cmp	w6, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	mov	x6, #0xe                // =14
               	mvn	x16, x6
               	ldclralh	w16, w17, [x0]
               	ldsetalh	w4, w16, [x0]
               	ldeoralh	w2, w16, [x0]
               	ldrh	w4, [x0]
               	cmp	w4, #0xa
               	b.ne	<addr>
               	strh	w3, [x0]
               	mov	x4, #0x5                // =5
               	swpalh	w4, w16, [x0]
               	ldrh	w4, [x0]
               	cmp	w4, #0x5
               	b.ne	<addr>
               	strh	w3, [x0]
               	mov	x4, x3
               	casalh	w4, w1, [x0]
               	cmp	w4, w3
               	b.ne	<addr>
               	ldrh	w4, [x0]
               	cmp	w4, #0x9
               	b.ne	<addr>
               	strh	w3, [x0]
               	mov	x4, #0xfde9             // =65001
               	mov	x6, x4
               	casalh	w6, w1, [x0]
               	cmp	w6, w4
               	b.eq	<addr>
               	ldrh	w7, [x0]
               	mov	x17, #0xfde8            // =65000
               	cmp	w7, w17
               	b.ne	<addr>
               	mov	x17, #0xfde8            // =65000
               	cmp	w6, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	mov	x6, x4
               	casalh	w6, w1, [x0]
               	cmp	w6, w4
               	b.eq	<addr>
               	ldrh	w7, [x0]
               	mov	x17, #0xfde8            // =65000
               	cmp	w7, w17
               	b.ne	<addr>
               	mov	x17, #0xfde8            // =65000
               	cmp	w6, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	strh	w3, [x5, #0x4a]
               	mov	x6, x3
               	casalh	w6, w1, [x0]
               	cmp	w6, w3
               	b.ne	<addr>
               	ldrh	w6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrh	w6, [x5, #0x4a]
               	mov	x17, #0xfde8            // =65000
               	cmp	w6, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	strh	w4, [x5, #0x4a]
               	mov	x6, x4
               	casalh	w6, w1, [x0]
               	cmp	w6, w4
               	cset	x7, eq
               	cbz	x7, <addr>
               	cbnz	w7, <addr>
               	ldrh	w6, [x0]
               	mov	x17, #0xfde8            // =65000
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrh	w5, [x5, #0x4a]
               	mov	x17, #0xfde8            // =65000
               	cmp	w5, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	ldrh	w5, [x0]
               	mov	x17, #0xfde8            // =65000
               	cmp	w5, w17
               	b.ne	<addr>
               	stlrh	w4, [x0]
               	ldaprh	w4, [x0]
               	mov	x17, #0xfde9            // =65001
               	cmp	w4, w17
               	b.ne	<addr>
               	ldaprh	w4, [x0]
               	mov	x17, #0xfde9            // =65001
               	cmp	w4, w17
               	b.ne	<addr>
               	stlrh	w3, [x0]
               	ldarh	w4, [x0]
               	mov	x17, #0xfde8            // =65000
               	cmp	w4, w17
               	b.ne	<addr>
               	ldaddalh	w2, w4, [x0]
               	and	x4, x4, #0xffff
               	mov	x17, #0xfde8            // =65000
               	cmp	w4, w17
               	b.ne	<addr>
               	ldrh	w4, [x0]
               	mov	x17, #0xfdeb            // =65003
               	cmp	w4, w17
               	b.ne	<addr>
               	neg	x16, x2
               	ldaddalh	w16, w4, [x0]
               	and	x4, x4, #0xffff
               	sub	x4, x4, #0x3
               	and	x4, x4, #0xffff
               	mov	x17, #0xfde8            // =65000
               	cmp	w4, w17
               	b.ne	<addr>
               	ldrh	w4, [x0]
               	mov	x17, #0xfde8            // =65000
               	cmp	w4, w17
               	b.ne	<addr>
               	mov	x4, #0x6                // =6
               	ldeoralh	w4, w5, [x0]
               	and	x5, x5, #0xffff
               	mov	x17, #0xfde8            // =65000
               	cmp	w5, w17
               	b.ne	<addr>
               	ldrh	w5, [x0]
               	mov	x17, #0xfdee            // =65006
               	cmp	w5, w17
               	b.ne	<addr>
               	strh	w3, [x0]
               	mov	x5, x3
               	casalh	w5, w1, [x0]
               	mov	x17, #0xfde8            // =65000
               	cmp	w5, w17
               	b.ne	<addr>
               	ldrh	w5, [x0]
               	cmp	w5, #0x9
               	b.ne	<addr>
               	mov	x5, #0x8                // =8
               	mov	x6, x3
               	casalh	w6, w5, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrh	w6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	mov	x6, x1
               	casalh	w6, w3, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrh	w3, [x0]
               	mov	x17, #0xfde8            // =65000
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x3, x1
               	casalh	w3, w5, [x0]
               	cmp	w3, #0x9
               	b.eq	<addr>
               	ldrh	w3, [x0]
               	mov	x17, #0xfde8            // =65000
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x3, #0x7                // =7
               	swpah	w3, w3, [x0]
               	and	x3, x3, #0xffff
               	mov	x17, #0xfde8            // =65000
               	cmp	w3, w17
               	b.ne	<addr>
               	ldrh	w3, [x0]
               	cmp	w3, #0x7
               	b.ne	<addr>
               	mov	x3, #0x0                // =0
               	stlrh	w3, [x0]
               	ldrh	w0, [x0]
               	cbnz	w0, <addr>
               	adrp	x5, <page>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x3, #-0x1170            // =-4464
               	movk	x3, #0xfffe, lsl #16
               	str	w3, [x0]
               	ldaddal	w2, w6, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrsw	x6, [x0]
               	mov	x17, #-0x116d           // =-4461
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.eq	<addr>
               	mov	x0, #0x8e               // =142
               	b	<addr>
               	str	w3, [x0]
               	neg	x16, x2
               	ldaddal	w16, w6, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrsw	x6, [x0]
               	mov	x17, #-0x1173           // =-4467
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	mvn	x16, x4
               	ldclral	w16, w6, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrsw	x6, [x0]
               	cbnz	w6, <addr>
               	str	w3, [x0]
               	ldsetal	w4, w6, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrsw	x6, [x0]
               	mov	x17, #-0x116a           // =-4458
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	ldeoral	w4, w6, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrsw	x6, [x0]
               	mov	x17, #-0x116a           // =-4458
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	swpal	w1, w6, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrsw	x6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	str	w3, [x0]
               	ldaddal	w2, w6, [x0]
               	add	x6, x6, #0x3
               	mov	x17, #-0x116d           // =-4461
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrsw	x6, [x0]
               	mov	x17, #-0x116d           // =-4461
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	neg	x16, x2
               	ldaddal	w16, w6, [x0]
               	sub	x6, x6, #0x3
               	mov	x17, #-0x1173           // =-4467
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrsw	x6, [x0]
               	mov	x17, #-0x1173           // =-4467
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	mvn	x16, x4
               	ldclral	w16, w6, [x0]
               	and	x6, x6, x4
               	cbnz	w6, <addr>
               	ldrsw	x6, [x0]
               	cbnz	w6, <addr>
               	str	w3, [x0]
               	ldsetal	w4, w6, [x0]
               	orr	x6, x6, x4
               	mov	x17, #-0x116a           // =-4458
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrsw	x6, [x0]
               	mov	x17, #-0x116a           // =-4458
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	ldeoral	w4, w6, [x0]
               	eor	x4, x6, x4
               	mov	x17, #-0x116a           // =-4458
               	movk	x17, #0xfffe, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	ldrsw	x4, [x0]
               	mov	x17, #-0x116a           // =-4458
               	movk	x17, #0xfffe, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	ldaddal	w2, w16, [x0]
               	mov	x4, #0x1                // =1
               	neg	x16, x4
               	ldaddal	w16, w17, [x0]
               	ldrsw	x6, [x0]
               	mov	x17, #-0x116e           // =-4462
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	mov	x6, #0xe                // =14
               	mvn	x16, x6
               	ldclral	w16, w17, [x0]
               	ldsetal	w4, w16, [x0]
               	ldeoral	w2, w16, [x0]
               	ldrsw	x4, [x0]
               	cmp	w4, #0x2
               	b.ne	<addr>
               	str	w3, [x0]
               	mov	x4, #0x5                // =5
               	swpal	w4, w16, [x0]
               	ldrsw	x4, [x0]
               	cmp	w4, #0x5
               	b.ne	<addr>
               	str	w3, [x0]
               	mov	x4, x3
               	casal	w4, w1, [x0]
               	mov	x17, #0xee90            // =61072
               	movk	x17, #0xfffe, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	ldrsw	x4, [x0]
               	cmp	w4, #0x9
               	b.ne	<addr>
               	str	w3, [x0]
               	mov	x4, #-0x116f            // =-4463
               	movk	x4, #0xfffe, lsl #16
               	mov	x6, x4
               	casal	w6, w1, [x0]
               	mov	x17, #0xee91            // =61073
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.eq	<addr>
               	ldrsw	x7, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w7, w17
               	b.ne	<addr>
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	mov	x6, x4
               	casal	w6, w1, [x0]
               	mov	x17, #0xee91            // =61073
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.eq	<addr>
               	ldrsw	x7, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w7, w17
               	b.ne	<addr>
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	str	w3, [x5, #0x28]
               	mov	x6, x3
               	casal	w6, w1, [x0]
               	mov	x17, #0xee90            // =61072
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldrsw	x6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrsw	x6, [x5, #0x28]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	str	w4, [x5, #0x28]
               	mov	x6, x4
               	casal	w6, w1, [x0]
               	mov	x17, #0xee91            // =61073
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.eq	<addr>
               	str	w6, [x5, #0x28]
               	ldrsw	x5, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w5, w17
               	b.ne	<addr>
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	ldr	w5, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w5, w17
               	b.ne	<addr>
               	stlr	w4, [x0]
               	ldapr	w4, [x0]
               	mov	x17, #-0x116f           // =-4463
               	movk	x17, #0xfffe, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	ldapr	w4, [x0]
               	mov	x17, #-0x116f           // =-4463
               	movk	x17, #0xfffe, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	stlr	w3, [x0]
               	ldar	w4, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	ldaddal	w2, w4, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	ldrsw	x4, [x0]
               	mov	x17, #-0x116d           // =-4461
               	movk	x17, #0xfffe, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	neg	x16, x2
               	ldaddal	w16, w4, [x0]
               	sub	x4, x4, #0x3
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	ldrsw	x4, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	mov	x4, #0x6                // =6
               	ldeoral	w4, w5, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w5, w17
               	b.ne	<addr>
               	ldrsw	x5, [x0]
               	mov	x17, #-0x116a           // =-4458
               	movk	x17, #0xfffe, lsl #16
               	cmp	w5, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	mov	x5, x3
               	casal	w5, w1, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w5, w17
               	b.ne	<addr>
               	ldrsw	x5, [x0]
               	cmp	w5, #0x9
               	b.ne	<addr>
               	mov	x5, #0x8                // =8
               	mov	x6, x3
               	casal	w6, w5, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrsw	x6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	mov	x6, x1
               	casal	w6, w3, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldrsw	x3, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x3, x1
               	casal	w3, w5, [x0]
               	cmp	w3, #0x9
               	b.eq	<addr>
               	ldrsw	x3, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x3, #0x7                // =7
               	swpa	w3, w3, [x0]
               	mov	x17, #-0x1170           // =-4464
               	movk	x17, #0xfffe, lsl #16
               	cmp	w3, w17
               	b.ne	<addr>
               	ldrsw	x3, [x0]
               	cmp	w3, #0x7
               	b.ne	<addr>
               	mov	x3, #0x0                // =0
               	stlr	w3, [x0]
               	ldrsw	x0, [x0]
               	cbnz	w0, <addr>
               	adrp	x5, <page>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x3, #0x2800             // =10240
               	movk	x3, #0xee6b, lsl #16
               	str	w3, [x0]
               	ldadd	w2, w6, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldr	w6, [x0]
               	mov	x17, #0x2803            // =10243
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.eq	<addr>
               	mov	x0, #0x94               // =148
               	b	<addr>
               	str	w3, [x0]
               	neg	x16, x2
               	ldadd	w16, w6, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldr	w6, [x0]
               	mov	x17, #0x27fd            // =10237
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	mvn	x16, x4
               	ldclr	w16, w6, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldr	w6, [x0]
               	cbnz	w6, <addr>
               	str	w3, [x0]
               	ldset	w4, w6, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldr	w6, [x0]
               	mov	x17, #0x2806            // =10246
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	ldeor	w4, w6, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldr	w6, [x0]
               	mov	x17, #0x2806            // =10246
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	swp	w1, w6, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldr	w6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	str	w3, [x0]
               	ldadd	w2, w6, [x0]
               	add	x6, x6, #0x3
               	mov	x17, #0x2803            // =10243
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldr	w6, [x0]
               	mov	x17, #0x2803            // =10243
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	neg	x16, x2
               	ldadd	w16, w6, [x0]
               	sub	x6, x6, #0x3
               	mov	x17, #0x27fd            // =10237
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldr	w6, [x0]
               	mov	x17, #0x27fd            // =10237
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	mvn	x16, x4
               	ldclr	w16, w6, [x0]
               	and	x6, x6, x4
               	cbnz	w6, <addr>
               	ldr	w6, [x0]
               	cbnz	w6, <addr>
               	str	w3, [x0]
               	ldset	w4, w6, [x0]
               	orr	x6, x6, x4
               	mov	x17, #0x2806            // =10246
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldr	w6, [x0]
               	mov	x17, #0x2806            // =10246
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	ldeor	w4, w6, [x0]
               	eor	x4, x6, x4
               	mov	x17, #0x2806            // =10246
               	movk	x17, #0xee6b, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	ldr	w4, [x0]
               	mov	x17, #0x2806            // =10246
               	movk	x17, #0xee6b, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	stadd	w2, [x0]
               	mov	x4, #0x1                // =1
               	neg	x16, x4
               	stadd	w16, [x0]
               	ldr	w6, [x0]
               	mov	x17, #0x2802            // =10242
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	mov	x6, #0xe                // =14
               	mvn	x16, x6
               	stclr	w16, [x0]
               	stset	w4, [x0]
               	steor	w2, [x0]
               	ldr	w4, [x0]
               	cmp	w4, #0x2
               	b.ne	<addr>
               	str	w3, [x0]
               	mov	x4, #0x5                // =5
               	swp	w4, wzr, [x0]
               	ldr	w4, [x0]
               	cmp	w4, #0x5
               	b.ne	<addr>
               	str	w3, [x0]
               	mov	x4, x3
               	cas	w4, w1, [x0]
               	cmp	w4, w3
               	b.ne	<addr>
               	ldr	w4, [x0]
               	cmp	w4, #0x9
               	b.ne	<addr>
               	str	w3, [x0]
               	mov	x4, #0x2801             // =10241
               	movk	x4, #0xee6b, lsl #16
               	mov	x6, x4
               	cas	w6, w1, [x0]
               	cmp	w6, w4
               	b.eq	<addr>
               	ldr	w7, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w7, w17
               	b.ne	<addr>
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	mov	x6, x4
               	cas	w6, w1, [x0]
               	cmp	w6, w4
               	b.eq	<addr>
               	ldr	w7, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w7, w17
               	b.ne	<addr>
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	str	w3, [x5, #0x50]
               	mov	x6, x3
               	cas	w6, w1, [x0]
               	cmp	w6, w3
               	b.ne	<addr>
               	ldr	w6, [x0]
               	cmp	w6, #0x9
               	b.ne	<addr>
               	ldr	w6, [x5, #0x50]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	str	w4, [x5, #0x50]
               	mov	x6, x4
               	cas	w6, w1, [x0]
               	cmp	w6, w4
               	cset	x7, eq
               	cbz	x7, <addr>
               	cbnz	w7, <addr>
               	ldr	w6, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	ldr	w5, [x5, #0x50]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w5, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	ldr	w5, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w5, w17
               	b.ne	<addr>
               	stlr	w4, [x0]
               	ldapr	w4, [x0]
               	mov	x17, #0x2801            // =10241
               	movk	x17, #0xee6b, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	ldapr	w4, [x0]
               	mov	x17, #0x2801            // =10241
               	movk	x17, #0xee6b, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	stlr	w3, [x0]
               	ldar	w4, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	ldaddal	w2, w4, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	ldr	w4, [x0]
               	mov	x17, #0x2803            // =10243
               	movk	x17, #0xee6b, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	neg	x16, x2
               	ldaddal	w16, w2, [x0]
               	sub	x2, x2, #0x3
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w2, w17
               	b.ne	<addr>
               	ldr	w2, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w2, w17
               	b.ne	<addr>
               	mov	x2, #0x6                // =6
               	ldeoral	w2, w2, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w2, w17
               	b.ne	<addr>
               	ldr	w2, [x0]
               	mov	x17, #0x2806            // =10246
               	movk	x17, #0xee6b, lsl #16
               	cmp	w2, w17
               	b.ne	<addr>
               	str	w3, [x0]
               	mov	x2, x3
               	casal	w2, w1, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w2, w17
               	b.ne	<addr>
               	ldr	w2, [x0]
               	cmp	w2, #0x9
               	b.ne	<addr>
               	mov	x2, #0x8                // =8
               	mov	x4, x3
               	casal	w4, w2, [x0]
               	cmp	w4, #0x9
               	b.ne	<addr>
               	ldr	w4, [x0]
               	cmp	w4, #0x9
               	b.ne	<addr>
               	mov	x4, x1
               	casal	w4, w3, [x0]
               	cmp	w4, #0x9
               	b.ne	<addr>
               	ldr	w3, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w3, w17
               	b.ne	<addr>
               	casal	w1, w2, [x0]
               	cmp	w1, #0x9
               	b.eq	<addr>
               	ldr	w1, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x1, #0x7                // =7
               	swpa	w1, w1, [x0]
               	mov	x17, #0x2800            // =10240
               	movk	x17, #0xee6b, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	ldr	w1, [x0]
               	cmp	w1, #0x7
               	b.ne	<addr>
               	mov	x1, #0x0                // =0
               	stlr	w1, [x0]
               	ldr	w0, [x0]
               	cbnz	w0, <addr>
               	bl	<addr>
               	cbnz	w0, <addr>
               	adrp	x5, <page>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #-0x7000000000000000 // =-8070450532247928832
               	str	x1, [x0]
               	mov	x4, #0x3                // =3
               	ldadda	x4, x2, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x2, x17
               	b.ne	<addr>
               	ldr	x2, [x0]
               	mov	x17, #0x3               // =3
               	movk	x17, #0x9000, lsl #48
               	cmp	x2, x17
               	b.eq	<addr>
               	mov	x0, #0x95               // =149
               	b	<addr>
               	str	x1, [x0]
               	neg	x16, x4
               	ldadda	x16, x2, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x2, x17
               	b.ne	<addr>
               	ldr	x2, [x0]
               	mov	x17, #-0x3              // =-3
               	movk	x17, #0x8fff, lsl #48
               	cmp	x2, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	mov	x2, #0x6                // =6
               	mvn	x16, x2
               	ldclra	x16, x3, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x3, x17
               	b.ne	<addr>
               	ldr	x3, [x0]
               	cbnz	x3, <addr>
               	str	x1, [x0]
               	ldseta	x2, x3, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x3, x17
               	b.ne	<addr>
               	ldr	x3, [x0]
               	mov	x17, #0x6               // =6
               	movk	x17, #0x9000, lsl #48
               	cmp	x3, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	ldeora	x2, x3, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x3, x17
               	b.ne	<addr>
               	ldr	x3, [x0]
               	mov	x17, #0x6               // =6
               	movk	x17, #0x9000, lsl #48
               	cmp	x3, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	mov	x3, #0x9                // =9
               	swpa	x3, x6, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x6, x17
               	b.ne	<addr>
               	ldr	x6, [x0]
               	cmp	x6, #0x9
               	b.ne	<addr>
               	str	x1, [x0]
               	ldadda	x4, x6, [x0]
               	add	x6, x6, #0x3
               	mov	x17, #0x3               // =3
               	movk	x17, #0x9000, lsl #48
               	cmp	x6, x17
               	b.ne	<addr>
               	ldr	x6, [x0]
               	mov	x17, #0x3               // =3
               	movk	x17, #0x9000, lsl #48
               	cmp	x6, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	neg	x16, x4
               	ldadda	x16, x6, [x0]
               	sub	x6, x6, #0x3
               	mov	x17, #-0x3              // =-3
               	movk	x17, #0x8fff, lsl #48
               	cmp	x6, x17
               	b.ne	<addr>
               	ldr	x6, [x0]
               	mov	x17, #-0x3              // =-3
               	movk	x17, #0x8fff, lsl #48
               	cmp	x6, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	mvn	x16, x2
               	ldclra	x16, x6, [x0]
               	and	x6, x6, x2
               	cbnz	w6, <addr>
               	ldr	x6, [x0]
               	cbnz	x6, <addr>
               	str	x1, [x0]
               	ldseta	x2, x6, [x0]
               	orr	x6, x6, x2
               	mov	x17, #0x6               // =6
               	movk	x17, #0x9000, lsl #48
               	cmp	x6, x17
               	b.ne	<addr>
               	ldr	x6, [x0]
               	mov	x17, #0x6               // =6
               	movk	x17, #0x9000, lsl #48
               	cmp	x6, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	ldeora	x2, x6, [x0]
               	eor	x2, x6, x2
               	mov	x17, #0x6               // =6
               	movk	x17, #0x9000, lsl #48
               	cmp	x2, x17
               	b.ne	<addr>
               	ldr	x2, [x0]
               	mov	x17, #0x6               // =6
               	movk	x17, #0x9000, lsl #48
               	cmp	x2, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	ldadda	x4, x16, [x0]
               	mov	x2, #0x1                // =1
               	neg	x16, x2
               	ldadda	x16, x17, [x0]
               	ldr	x6, [x0]
               	mov	x17, #0x2               // =2
               	movk	x17, #0x9000, lsl #48
               	cmp	x6, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	mov	x6, #0xe                // =14
               	mvn	x16, x6
               	ldclra	x16, x17, [x0]
               	ldseta	x2, x16, [x0]
               	ldeora	x4, x16, [x0]
               	ldr	x2, [x0]
               	cmp	x2, #0x2
               	b.ne	<addr>
               	str	x1, [x0]
               	mov	x2, #0x5                // =5
               	swpa	x2, x16, [x0]
               	ldr	x2, [x0]
               	cmp	x2, #0x5
               	b.ne	<addr>
               	str	x1, [x0]
               	mov	x2, x1
               	casa	x2, x3, [x0]
               	cmp	x2, x1
               	b.ne	<addr>
               	ldr	x2, [x0]
               	cmp	x2, #0x9
               	b.ne	<addr>
               	str	x1, [x0]
               	mov	x2, #0x1                // =1
               	movk	x2, #0x9000, lsl #48
               	mov	x6, x2
               	casa	x6, x3, [x0]
               	cmp	x6, x2
               	b.eq	<addr>
               	ldr	x7, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x7, x17
               	b.ne	<addr>
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x6, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	mov	x6, x2
               	casa	x6, x3, [x0]
               	cmp	x6, x2
               	b.eq	<addr>
               	ldr	x7, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x7, x17
               	b.ne	<addr>
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x6, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	str	x1, [x5, #0x60]
               	mov	x6, x1
               	casa	x6, x3, [x0]
               	cmp	x6, x1
               	b.ne	<addr>
               	ldr	x6, [x0]
               	cmp	x6, #0x9
               	b.ne	<addr>
               	ldr	x6, [x5, #0x60]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x6, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	str	x2, [x5, #0x60]
               	mov	x6, x2
               	casa	x6, x3, [x0]
               	cmp	x6, x2
               	cset	x7, eq
               	cbz	x7, <addr>
               	cbnz	w7, <addr>
               	ldr	x6, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x6, x17
               	b.ne	<addr>
               	ldr	x5, [x5, #0x60]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x5, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	ldr	x5, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x5, x17
               	b.ne	<addr>
               	stlr	x2, [x0]
               	ldapr	x2, [x0]
               	mov	x17, #0x1               // =1
               	movk	x17, #0x9000, lsl #48
               	cmp	x2, x17
               	b.ne	<addr>
               	ldapr	x2, [x0]
               	mov	x17, #0x1               // =1
               	movk	x17, #0x9000, lsl #48
               	cmp	x2, x17
               	b.ne	<addr>
               	stlr	x1, [x0]
               	ldar	x2, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x2, x17
               	b.ne	<addr>
               	ldaddal	x4, x2, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x2, x17
               	b.ne	<addr>
               	ldr	x2, [x0]
               	mov	x17, #0x3               // =3
               	movk	x17, #0x9000, lsl #48
               	cmp	x2, x17
               	b.ne	<addr>
               	neg	x16, x4
               	ldaddal	x16, x2, [x0]
               	sub	x2, x2, #0x3
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x2, x17
               	b.ne	<addr>
               	ldr	x2, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x2, x17
               	b.ne	<addr>
               	mov	x2, #0x6                // =6
               	ldeoral	x2, x2, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x2, x17
               	b.ne	<addr>
               	ldr	x2, [x0]
               	mov	x17, #0x6               // =6
               	movk	x17, #0x9000, lsl #48
               	cmp	x2, x17
               	b.ne	<addr>
               	str	x1, [x0]
               	mov	x2, x1
               	casal	x2, x3, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x2, x17
               	b.ne	<addr>
               	ldr	x2, [x0]
               	cmp	x2, #0x9
               	b.ne	<addr>
               	mov	x2, #0x8                // =8
               	mov	x4, x1
               	casal	x4, x2, [x0]
               	cmp	x4, #0x9
               	b.ne	<addr>
               	ldr	x4, [x0]
               	cmp	x4, #0x9
               	b.ne	<addr>
               	mov	x4, x3
               	casal	x4, x1, [x0]
               	cmp	x4, #0x9
               	b.ne	<addr>
               	ldr	x1, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x1, x17
               	b.ne	<addr>
               	mov	x1, x3
               	casal	x1, x2, [x0]
               	cmp	x1, #0x9
               	b.eq	<addr>
               	ldr	x1, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x1, x17
               	b.ne	<addr>
               	mov	x5, #0x7                // =7
               	swpa	x5, x1, [x0]
               	mov	x17, #-0x7000000000000000 // =-8070450532247928832
               	cmp	x1, x17
               	b.ne	<addr>
               	ldr	x1, [x0]
               	cmp	x1, #0x7
               	b.ne	<addr>
               	mov	x2, #0x0                // =0
               	stlr	x2, [x0]
               	ldr	x0, [x0]
               	cbnz	x0, <addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [x1]
               	add	x3, x0, #0x4
               	mov	x4, x0
               	casal	x4, x3, [x1]
               	cmp	x4, x0
               	b.ne	<addr>
               	ldr	x4, [x1]
               	cmp	x4, x3
               	b.eq	<addr>
               	mov	x0, #0xa6               // =166
               	b	<addr>
               	mov	x4, x0
               	casal	x4, x0, [x1]
               	cmp	x4, x0
               	cset	x6, eq
               	cbz	x6, <addr>
               	cbnz	w6, <addr>
               	mov	x4, x0
               	cmp	x4, x3
               	b.eq	<addr>
               	mov	x0, #0xa7               // =167
               	b	<addr>
               	swpl	x0, x4, [x1]
               	cmp	x4, x3
               	b.ne	<addr>
               	ldr	x1, [x1]
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0xa8               // =168
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xa                // =10
               	str	w1, [x0]
               	mov	x4, #0x5                // =5
               	ldaddal	w4, w1, [x0]
               	cmp	w1, #0xa
               	b.ne	<addr>
               	ldar	w1, [x0]
               	cmp	w1, #0xf
               	b.eq	<addr>
               	mov	x0, #0xab               // =171
               	b	<addr>
               	mov	x1, #0x3                // =3
               	neg	x16, x1
               	ldaddl	w16, w1, [x0]
               	cmp	w1, #0xf
               	b.eq	<addr>
               	mov	x0, #0xac               // =172
               	b	<addr>
               	mov	x1, #0x40               // =64
               	ldseta	w1, w1, [x0]
               	cmp	w1, #0xc
               	b.eq	<addr>
               	mov	x0, #0xad               // =173
               	b	<addr>
               	mov	x1, #0x48               // =72
               	mvn	x16, x1
               	ldclral	w16, w1, [x0]
               	cmp	w1, #0x4c
               	b.eq	<addr>
               	mov	x0, #0xae               // =174
               	b	<addr>
               	mov	x1, #0x1                // =1
               	ldeor	w1, w3, [x0]
               	cmp	w3, #0x48
               	b.eq	<addr>
               	mov	x0, #0xaf               // =175
               	b	<addr>
               	mov	x3, #-0x1               // =-1
               	swpa	w3, w6, [x0]
               	cmp	w6, #0x49
               	b.eq	<addr>
               	mov	x0, #0xb0               // =176
               	b	<addr>
               	mov	x6, #0x4                // =4
               	mov	x7, x3
               	casal	w7, w6, [x0]
               	cmn	w7, #0x1
               	b.ne	<addr>
               	ldar	w6, [x0]
               	cmp	w6, #0x4
               	b.eq	<addr>
               	mov	x0, #0xb2               // =178
               	b	<addr>
               	casa	w3, w4, [x0]
               	cmn	w3, #0x1
               	b.ne	<addr>
               	mov	x0, #0xb3               // =179
               	b	<addr>
               	cmp	w3, #0x4
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x3, #-0xf200            // =-61952
               	movk	x3, #0xd5fa, lsl #16
               	movk	x3, #0xfffe, lsl #32
               	stlr	x3, [x0]
               	mov	x4, x3
               	casal	x4, x5, [x0]
               	cmp	x4, x3
               	b.ne	<addr>
               	ldapr	x0, [x0]
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0xb8               // =184
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	swpab	w1, w3, [x0]
               	sxtb	x3, w3
               	cbz	w3, <addr>
               	mov	x0, #0xbc               // =188
               	b	<addr>
               	swpalb	w1, w3, [x0]
               	sxtb	x3, w3
               	cbnz	w3, <addr>
               	mov	x0, #0xbd               // =189
               	b	<addr>
               	stlrb	w2, [x0]
               	swpalb	w1, w3, [x0]
               	sxtb	x3, w3
               	cbz	w3, <addr>
               	mov	x0, #0xbf               // =191
               	b	<addr>
               	stlrb	w2, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	swpb	w1, w3, [x0]
               	and	x3, x3, #0xff
               	cbnz	w3, <addr>
               	swpalb	w1, w0, [x0]
               	and	x0, x0, #0xff
               	cbnz	w0, <addr>
               	mov	x0, #0xc1               // =193
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	stlrb	w2, [x0]
               	ldrb	w0, [x0]
               	cbz	w0, <addr>
               	mov	x0, #0xc3               // =195
               	b	<addr>
               	mov	x0, x2
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	x6, [x5, #0x60]
               	b	<addr>
               	str	x6, [x5, #0x60]
               	b	<addr>
               	str	w6, [x5, #0x50]
               	b	<addr>
               	str	w6, [x5, #0x50]
               	b	<addr>
               	str	w6, [x5, #0x28]
               	b	<addr>
               	strh	w6, [x5, #0x4a]
               	b	<addr>
               	strh	w6, [x5, #0x4a]
               	b	<addr>
               	strh	w6, [x5, #0x46]
               	b	<addr>
               	strb	w6, [x5, #0x43]
               	b	<addr>
               	strb	w6, [x5, #0x41]
               	b	<addr>
