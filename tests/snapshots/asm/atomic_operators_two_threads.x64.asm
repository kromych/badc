
atomic_operators_two_threads.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<worker>:
               	subq	$0x98, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	andl	$0xff, %edi
               	movb	%dil, 0x90(%rsp)
               	movb	%dil, 0x91(%rsp)
               	movb	%dil, 0x92(%rsp)
               	xorl	%r15d, %r15d
               	jmp	<addr>
               	incl	%r15d
               	nopw	(%rax,%rax)
               	cmpl	$0x4e20, %r15d          # imm = 0x4E20
               	jge	<addr>
               	leaq	<rip>, %rax # <addr>
               	lock
               	addl	$0x1, (%rax)
               	leaq	<rip>, %rax # <addr>
               	lock
               	subq	$0x1, (%rax)
               	leaq	<rip>, %rax # <addr>
               	lock
               	addb	$0x1, (%rax)
               	leaq	<rip>, %rax # <addr>
               	lock
               	addq	$0x8, (%rax)
               	leaq	<rip>, %rdx # <addr>
               	movl	(%rdx), %ecx
               	jmp	<addr>
               	movq	%rax, %rcx
               	leal	(%rcx,%rcx,2), %esi
               	movl	%ecx, %eax
               	lock
               	cmpxchgl	%esi, (%rdx)
               	cmpl	%ecx, %eax
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx), %rcx
               	jmp	<addr>
               	movq	%rax, %rcx
               	movq	%rcx, %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	movq	%xmm0, %rsi
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdx)
               	nop
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	<rip>, %r14 # <addr>
               	movabsq	$0x3fd0000000000000, %r10 # imm = 0x3FD0000000000000
               	movq	%r10, 0x88(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rcx # <addr>
               	leaq	0xa8(%rsp), %rbx
               	movq	%rax, 0xa8(%rsp)
               	movq	%rcx, 0xb0(%rsp)
               	leaq	0x40(%rsp), %rbp
               	movsd	0x88(%rsp), %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x50(%rsp)
               	leaq	0x50(%rsp), %r9
               	movq	%rbx, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	fstpt	0x60(%rsp)
               	leaq	0x60(%rsp), %rax
               	movups	(%rbx), %xmm14
               	movups	%xmm14, (%rbp)
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rbp)
               	movq	%rbx, %r10
               	movq	%r10, -0x40(%rsp)
               	movq	%rbp, %r10
               	movq	%r14, %r11
               	movq	%rbx, -0x48(%rsp)
               	movq	(%r10), %rbx
               	movq	0x8(%r10), %rcx
               	movq	-0x40(%rsp), %r10
               	movq	(%r10), %rax
               	movq	0x8(%r10), %rdx
               	lock
               	cmpxchg16b	(%r11)
               	je	<addr>
               	movq	%rax, (%r10)
               	movq	%rdx, 0x8(%r10)
               	sete	%cl
               	movzbq	%cl, %r10
               	movq	-0x48(%rsp), %rbx
               	movq	%r10, %rax
               	nopl	(%rax)
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	leaq	0xb8(%rsp), %rax
               	movq	%rcx, 0xb8(%rsp)
               	movq	%rdx, 0xc0(%rsp)
               	leaq	0x70(%rsp), %rcx
               	movq	0xb8(%rsp), %rdx
               	movq	0xc0(%rsp), %r8
               	leaq	0x1(%rdx), %rsi
               	cmpq	%rdx, %rsi
               	setb	%dl
               	movzbq	%dl, %rdx
               	incq	%r8
               	addq	%r8, %rdx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	%rsi, 0x70(%rsp)
               	movq	%rdx, 0x78(%rsp)
               	movq	%rax, %r10
               	movq	%r10, -0x40(%rsp)
               	movq	%rcx, %r10
               	movq	%rdi, %r11
               	movq	%rbx, -0x48(%rsp)
               	movq	%rax, -0x50(%rsp)
               	movq	%rcx, -0x58(%rsp)
               	movq	(%r10), %rbx
               	movq	0x8(%r10), %rcx
               	movq	-0x40(%rsp), %r10
               	movq	(%r10), %rax
               	movq	0x8(%r10), %rdx
               	lock
               	cmpxchg16b	(%r11)
               	je	<addr>
               	movq	%rax, (%r10)
               	movq	%rdx, 0x8(%r10)
               	sete	%cl
               	movzbq	%cl, %r10
               	movq	-0x58(%rsp), %rcx
               	movq	-0x50(%rsp), %rax
               	movq	-0x48(%rsp), %rbx
               	movq	%r10, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movzbq	(%rdx), %rcx
               	jmp	<addr>
               	movq	%rax, %rcx
               	movsbq	%cl, %rax
               	cmpl	$0x1, %eax
               	setne	%sil
               	movzbq	%sil, %rsi
               	movzbq	%cl, %rax
               	lock
               	cmpxchgb	%sil, (%rdx)
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movl	$0x3, %edi
               	leaq	<rip>, %rsi # <addr>
               	leaq	0x90(%rsp), %rdx
               	movl	$0x5, %ecx
               	callq	<addr>
               	movl	$0x3, %edi
               	leaq	<rip>, %rsi # <addr>
               	leaq	0xc8(%rsp), %rdx
               	movl	$0x5, %ecx
               	callq	<addr>
               	movzbq	0xc8(%rsp), %rcx
               	movzbq	0xc9(%rsp), %rax
               	movzbq	0xca(%rsp), %rdx
               	cmpl	%eax, %ecx
               	jne	<addr>
               	nopl	(%rax,%rax)
               	cmpl	%edx, %eax
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	lock
               	addl	$0x1, (%rax)
               	jmp	<addr>
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x98, %rsp
               	retq

<main>:
               	subq	$0x90, %rsp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	leaq	<rip>, %rax # <addr>
               	leaq	<rip>, %rcx # <addr>
               	movq	%rcx, %r10
               	xchgq	%r10, (%rax)
               	xorl	%edi, %edi
               	movl	$0x2, %esi
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	%rbx, %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movq	%rax, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$0x0, 0x48(%rsp)
               	je	<addr>
               	testq	%rbx, %rbx
               	jne	<addr>
               	movl	$0x70, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	movq	0x48(%rsp), %r11
               	leaq	0x58(%rsp), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	movl	$0x1, %ecx
               	callq	*%r11
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x58(%rsp), %rax
               	leaq	0x8(%rax), %rdi
               	movq	0x48(%rsp), %r11
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	movl	$0x2, %ecx
               	callq	*%r11
               	testl	%eax, %eax
               	jne	<addr>
               	movq	0x58(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	*%rbx
               	movq	0x60(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	*%rbx
               	leaq	<rip>, %rax # <addr>
               	movl	(%rax), %eax
               	cmpl	$0x9c40, %eax           # imm = 0x9C40
               	je	<addr>
               	movl	$0x71, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax), %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x72, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	movzbq	(%rax), %rax
               	cmpl	$0x40, %eax
               	je	<addr>
               	movl	$0x73, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax), %rax
               	leaq	<rip>, %rcx # <addr>
               	addq	$0x4e200, %rcx          # imm = 0x4E200
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x74, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	xorl	%eax, %eax
               	movl	$0x1, %ecx
               	leal	(%rcx,%rcx,2), %ecx
               	leal	(%rcx,%rcx,2), %ecx
               	leal	(%rcx,%rcx,2), %ecx
               	leal	(%rcx,%rcx,2), %ecx
               	addl	$0x4, %eax
               	cmpl	$0x9c40, %eax           # imm = 0x9C40
               	jl	<addr>
               	leaq	<rip>, %rax # <addr>
               	movl	(%rax), %eax
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x77, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax), %rax
               	movq	%rax, %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x78, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x70(%rsp), %rcx
               	movq	$0x0, 0x70(%rsp)
               	movq	$0x0, 0x78(%rsp)
               	leaq	0x80(%rsp), %rdx
               	movq	$0x0, 0x80(%rsp)
               	movq	$0x0, 0x88(%rsp)
               	movq	%rcx, %r10
               	movq	%r10, -0x40(%rsp)
               	movq	%rdx, %r10
               	movq	%rax, %r11
               	movq	%rbx, -0x48(%rsp)
               	movq	(%r10), %rbx
               	movq	0x8(%r10), %rcx
               	movq	-0x40(%rsp), %r10
               	movq	(%r10), %rax
               	movq	0x8(%r10), %rdx
               	lock
               	cmpxchg16b	(%r11)
               	je	<addr>
               	movq	%rax, (%r10)
               	movq	%rdx, 0x8(%r10)
               	sete	%cl
               	movzbq	%cl, %r10
               	movq	-0x48(%rsp), %rbx
               	movl	$0x2710, %edi           # imm = 0x2710
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x30(%rsp)
               	leaq	0x30(%rsp), %r9
               	leaq	0x70(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x79, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	leaq	0x90(%rsp), %rdx
               	movq	%rax, 0x90(%rsp)
               	movq	%rax, 0x98(%rsp)
               	leaq	0xa0(%rsp), %rsi
               	movq	%rax, 0xa0(%rsp)
               	movq	%rax, 0xa8(%rsp)
               	movq	%rdx, %r10
               	movq	%r10, -0x40(%rsp)
               	movq	%rsi, %r10
               	movq	%rcx, %r11
               	movq	%rbx, -0x48(%rsp)
               	movq	%rax, -0x50(%rsp)
               	movq	(%r10), %rbx
               	movq	0x8(%r10), %rcx
               	movq	-0x40(%rsp), %r10
               	movq	(%r10), %rax
               	movq	0x8(%r10), %rdx
               	lock
               	cmpxchg16b	(%r11)
               	je	<addr>
               	movq	%rax, (%r10)
               	movq	%rdx, 0x8(%r10)
               	sete	%cl
               	movzbq	%cl, %r10
               	movq	-0x50(%rsp), %rax
               	movq	-0x48(%rsp), %rbx
               	movq	0x90(%rsp), %rcx
               	movq	0x98(%rsp), %rdx
               	xorq	$0x9c40, %rcx           # imm = 0x9C40
               	xorq	$0x9c40, %rdx           # imm = 0x9C40
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7b, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	leaq	<rip>, %rcx # <addr>
               	movzbq	(%rcx), %rcx
               	movsbq	%cl, %rcx
               	testl	%ecx, %ecx
               	je	<addr>
               	movl	$0x7d, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	leaq	<rip>, %rcx # <addr>
               	movl	(%rcx), %ecx
               	testl	%ecx, %ecx
               	je	<addr>
               	movl	$0x7e, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
