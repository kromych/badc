
straight_line_block_merge.x64:	file format elf64-x86-64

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

<note>:
               	movq	%rdi, %rax
               	movl	<rip>, %ecx # <addr>
               	addq	%rax, %rcx
               	movl	%ecx, <rip> # <addr>
               	retq

<both>:
               	pushq	%rax
               	cmpl	$0x3, %edi
               	jge	<addr>
               	cmpl	$0x7, %esi
               	jge	<addr>
               	callq	<addr>
               	addq	$0x64, %rax
               	popq	%r11
               	retq
               	movq	$-0x1, %rax
               	popq	%r11
               	retq

<either>:
               	pushq	%rax
               	cmpl	$0x3, %edi
               	jl	<addr>
               	cmpl	$0x7, %esi
               	jge	<addr>
               	movq	%rsi, %rdi
               	callq	<addr>
               	addq	$0xc8, %rax
               	popq	%r11
               	retq
               	movq	$-0x2, %rax
               	popq	%r11
               	retq

<pick>:
               	testl	%edi, %edi
               	je	<addr>
               	movl	$0x1, %eax
               	movl	$0x2, %ecx
               	testl	%esi, %esi
               	cmoveq	%rcx, %rax
               	retq
               	movl	$0x3, %eax
               	movl	$0x4, %ecx
               	testl	%edx, %edx
               	cmoveq	%rcx, %rax
               	jmp	<addr>

<carry>:
               	subq	$0x18, %rsp
               	leaq	(%rdi,%rdi,2), %rax
               	leaq	0x1(%rax), %rcx
               	cmpl	$0x3, %edi
               	jge	<addr>
               	cmpl	$0x7, %esi
               	jge	<addr>
               	movq	%rcx, 0x8(%rsp)
               	movq	%rsi, %rdi
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	addq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
               	cmpl	$0x5, %edi
               	jg	<addr>
               	cmpl	$0x9, %esi
               	jle	<addr>
               	movq	%rcx, %rax
               	subq	%rsi, %rax
               	addq	$0x18, %rsp
               	retq
               	movq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<tally>:
               	xorl	%esi, %esi
               	movq	%rsi, %r8
               	jmp	<addr>
               	incq	%rsi
               	cmpl	$0x3e8, %esi            # imm = 0x3E8
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movq	%rsi, %rax
               	testl	%eax, %eax
               	jle	<addr>
               	imulq	$0x1999999a, %rax, %rdx # imm = 0x1999999A
               	shrq	$0x20, %rdx
               	imulq	$0xa, %rdx, %rdi
               	subq	%rdi, %rax
               	addq	%rax, %rcx
               	cmpl	%esi, %ecx
               	jg	<addr>
               	movq	%rdx, %rax
               	nopw	(%rax,%rax)
               	testl	%eax, %eax
               	jg	<addr>
               	cmpl	%esi, %ecx
               	jne	<addr>
               	incq	%r8
               	jmp	<addr>
               	movq	%r8, %rax
               	retq

<route>:
               	xorl	%eax, %eax
               	testl	%edi, %edi
               	je	<addr>
               	testl	%esi, %esi
               	je	<addr>
               	cmpl	$0x3, %edx
               	jl	<addr>
               	cmpl	$0x4, %edx
               	jl	<addr>
               	cmpl	$0x5, %edx
               	jl	<addr>
               	cmpl	$0x5, %edx
               	je	<addr>
               	movl	$0x13, %eax
               	addq	%rdi, %rax
               	retq
               	movl	$0xf, %eax
               	jmp	<addr>
               	movl	$0xe, %eax
               	jmp	<addr>
               	movl	$0xd, %eax
               	jmp	<addr>
               	cmpl	$0x1, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	jl	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	movl	$0xa, %eax
               	jmp	<addr>

<ladder>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx,%rdi,8), %rcx
               	jmpq	*%rcx
               	movl	$0x1, %eax
               	addq	$0x2, %rax
               	addq	$0x4, %rax
               	retq
               	jmp	<addr>
               	jmp	<addr>

<lift>:
               	movabsq	$0x3ff8000000000000, %r11 # imm = 0x3FF8000000000000
               	movq	%r11, %xmm1
               	vaddsd	%xmm0, %xmm1, %xmm0
               	retq

<liftf>:
               	movl	$0x3f400000, %r11d      # imm = 0x3F400000
               	movq	%r11, %xmm1
               	vaddss	%xmm0, %xmm1, %xmm0
               	retq

<main>:
               	pushq	%rax
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r13d, %r13d
               	movq	%r13, %rbx
               	movl	$0x4, %r12d
               	leaq	0x64(%r13), %r15
               	leaq	(%r13,%r13,2), %rax
               	leaq	0x1(%rax), %r14
               	jmp	<addr>
               	incq	%r12
               	cmpl	$0xa, %r12d
               	jge	<addr>
               	testl	%ebx, %ebx
               	jne	<addr>
               	movq	%r13, %rdi
               	movq	%r12, %rsi
               	nopl	(%rax)
               	callq	<addr>
               	cmpl	$0x3, %r13d
               	setl	%cl
               	movzbq	%cl, %rcx
               	cmpl	$0x7, %r12d
               	setl	%dl
               	movzbq	%dl, %rdx
               	andq	%rdx, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	negq	%rcx
               	movq	%rcx, %rdx
               	andq	%r15, %rdx
               	xorq	$-0x1, %rcx
               	orq	%rcx, %rdx
               	nopw	(%rax,%rax)
               	cmpl	%edx, %eax
               	je	<addr>
               	movl	$0x1, %ebx
               	testl	%ebx, %ebx
               	jne	<addr>
               	movq	%r13, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	cmpl	$0x3, %r13d
               	setl	%cl
               	movzbq	%cl, %rcx
               	cmpl	$0x7, %r12d
               	setl	%dl
               	movzbq	%dl, %rdx
               	orq	%rdx, %rcx
               	leaq	0xc8(%r12), %rdx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	negq	%rcx
               	andq	%rcx, %rdx
               	xorq	$-0x1, %rcx
               	andq	$-0x2, %rcx
               	orq	%rcx, %rdx
               	cmpl	%edx, %eax
               	je	<addr>
               	movl	$0x2, %ebx
               	cmpl	$0x3, %r13d
               	setl	%al
               	movzbq	%al, %rax
               	cmpl	$0x7, %r12d
               	setl	%cl
               	movzbq	%cl, %rcx
               	andq	%rcx, %rax
               	leaq	(%r14,%r12), %rcx
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	negq	%rax
               	andq	%rax, %rcx
               	xorq	$-0x1, %rax
               	andq	%r14, %rax
               	movq	%rcx, %rbp
               	orq	%rax, %rbp
               	nopl	(%rax,%rax)
               	testl	%ebx, %ebx
               	jne	<addr>
               	movq	%r13, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	cmpl	%ebp, %eax
               	je	<addr>
               	movl	$0x3, %ebx
               	jmp	<addr>
               	incq	%r13
               	cmpl	$0x6, %r13d
               	jl	<addr>
               	xorl	%r15d, %r15d
               	movq	%r15, %r13
               	andq	$0x4, %r13
               	movq	%r15, %r14
               	andq	$0x2, %r14
               	movq	%r15, %r12
               	andq	$0x1, %r12
               	testl	%ebx, %ebx
               	jne	<addr>
               	movq	%r13, %rdi
               	movq	%r12, %rdx
               	movq	%r14, %rsi
               	nopl	(%rax,%rax)
               	callq	<addr>
               	testl	%r14d, %r14d
               	setne	%cl
               	movzbq	%cl, %rcx
               	negq	%rcx
               	movq	%rcx, %rdx
               	andq	$0x1, %rdx
               	xorq	$-0x1, %rcx
               	andq	$0x2, %rcx
               	orq	%rcx, %rdx
               	testl	%r12d, %r12d
               	setne	%cl
               	movzbq	%cl, %rcx
               	negq	%rcx
               	movq	%rcx, %rsi
               	andq	$0x3, %rsi
               	xorq	$-0x1, %rcx
               	andq	$0x4, %rcx
               	orq	%rcx, %rsi
               	testl	%r13d, %r13d
               	setne	%cl
               	movzbq	%cl, %rcx
               	negq	%rcx
               	andq	%rcx, %rdx
               	xorq	$-0x1, %rcx
               	andq	%rsi, %rcx
               	orq	%rcx, %rdx
               	cmpl	%edx, %eax
               	je	<addr>
               	movl	$0x5, %ebx
               	movq	$-0x1, %r12
               	jmp	<addr>
               	incq	%r12
               	cmpl	$0x8, %r12d
               	jge	<addr>
               	testl	%r12d, %r12d
               	setge	%al
               	movzbq	%al, %rax
               	cmpl	$0x5, %r12d
               	setle	%cl
               	movzbq	%cl, %rcx
               	andq	%rcx, %rax
               	leaq	0xa(%r12), %rcx
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	negq	%rax
               	andq	%rax, %rcx
               	xorq	$-0x1, %rax
               	andq	$0x13, %rax
               	movq	%rcx, %rbp
               	orq	%rax, %rbp
               	nopl	(%rax)
               	testl	%ebx, %ebx
               	jne	<addr>
               	movq	%r13, %rdi
               	movq	%r12, %rdx
               	movq	%r14, %rsi
               	callq	<addr>
               	testl	%r13d, %r13d
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%r14d, %r14d
               	setne	%dl
               	movzbq	%dl, %rdx
               	andq	%rdx, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	negq	%rcx
               	andq	%rbp, %rcx
               	addq	%r13, %rcx
               	nop
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x6, %ebx
               	jmp	<addr>
               	incq	%r15
               	cmpl	$0x8, %r15d
               	jl	<addr>
               	testl	%ebx, %ebx
               	jne	<addr>
               	movl	$0x3e8, %edi            # imm = 0x3E8
               	callq	<addr>
               	cmpq	$0xa, %rax
               	je	<addr>
               	movl	$0x9, %ebx
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	cmpl	$0x3, %eax
               	setl	%sil
               	movzbq	%sil, %rsi
               	leaq	0x4(%rax), %rdi
               	movq	%rsi, %rcx
               	negq	%rcx
               	andq	%rcx, %rdi
               	addq	%rdi, %rdx
               	leaq	0x4(%rdx), %rdi
               	leaq	0x5(%rax), %rdx
               	andq	%rcx, %rdx
               	addq	%rdi, %rdx
               	addq	$0x5, %rdx
               	leaq	0x6(%rax), %rdi
               	andq	%rdi, %rcx
               	addq	%rdx, %rcx
               	leaq	0x6(%rcx), %rdx
               	movq	%rsi, %rcx
               	negq	%rcx
               	andq	$0x7, %rcx
               	addq	%rcx, %rdx
               	cmpl	$0x3, %eax
               	setl	%cl
               	movzbq	%cl, %rcx
               	negq	%rcx
               	movq	%rcx, %rsi
               	andq	$0x8, %rsi
               	addq	%rsi, %rdx
               	andq	$0x9, %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	$0x6, %eax
               	jl	<addr>
               	testl	%ebx, %ebx
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	%edx, %eax
               	je	<addr>
               	movl	$0x16, %ebx
               	movq	%rbx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	testl	%ebx, %ebx
               	jne	<addr>
               	movl	$0x13, %eax
               	xorl	%ecx, %ecx
               	imulq	$0x1999999a, %rax, %rdx # imm = 0x1999999A
               	shrq	$0x20, %rdx
               	imulq	$0xa, %rdx, %rsi
               	subq	%rsi, %rax
               	addq	%rax, %rcx
               	nop
               	cmpl	$0xa, %ecx
               	jg	<addr>
               	movq	%rdx, %rax
               	testl	%eax, %eax
               	jg	<addr>
               	cmpl	$0xa, %ecx
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movl	$0x13, %eax
               	xorl	%ecx, %ecx
               	imulq	$0x1999999a, %rax, %rdx # imm = 0x1999999A
               	shrq	$0x20, %rdx
               	imulq	$0xa, %rdx, %rsi
               	subq	%rsi, %rax
               	addq	%rax, %rcx
               	cmpl	$0x9, %ecx
               	jg	<addr>
               	movq	%rdx, %rax
               	testl	%eax, %eax
               	jg	<addr>
               	cmpl	$0x9, %ecx
               	je	<addr>
               	movl	$0x5b, %eax
               	xorl	%ecx, %ecx
               	imulq	$0x1999999a, %rax, %rdx # imm = 0x1999999A
               	shrq	$0x20, %rdx
               	imulq	$0xa, %rdx, %rsi
               	subq	%rsi, %rax
               	addq	%rax, %rcx
               	cmpl	$0x1, %ecx
               	jg	<addr>
               	movq	%rdx, %rax
               	nopl	(%rax,%rax)
               	testl	%eax, %eax
               	jg	<addr>
               	cmpl	$0x1, %ecx
               	jne	<addr>
               	movl	$0xa, %ebx
               	jmp	<addr>
               	testl	%ebx, %ebx
               	jne	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	cmpl	$0x7, %eax
               	jne	<addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	cmpl	$0x6, %eax
               	jne	<addr>
               	movl	$0x2, %edi
               	callq	<addr>
               	cmpl	$0x4, %eax
               	je	<addr>
               	movl	$0x12, %ebx
               	jmp	<addr>
               	testl	%ebx, %ebx
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x14, %ebx
               	jmp	<addr>
               	testl	%ebx, %ebx
               	jne	<addr>
               	movss	<rip>, %xmm0
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x15, %ebx
               	jmp	<addr>
