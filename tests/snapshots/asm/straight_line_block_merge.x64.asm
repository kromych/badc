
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
               	addl	%eax, %ecx
               	movl	%ecx, <rip> # <addr>
               	retq

<both>:
               	pushq	%rax
               	cmpl	$0x3, %edi
               	jge	<addr>
               	cmpl	$0x7, %esi
               	jge	<addr>
               	callq	<addr>
               	addl	$0x64, %eax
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
               	addl	$0xc8, %eax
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
               	leal	(%rdi,%rdi,2), %eax
               	leal	0x1(%rax), %ecx
               	cmpl	$0x3, %edi
               	jge	<addr>
               	cmpl	$0x7, %esi
               	jge	<addr>
               	movq	%rcx, 0x8(%rsp)
               	movq	%rsi, %rdi
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	addl	%ecx, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpl	$0x5, %edi
               	jg	<addr>
               	cmpl	$0x9, %esi
               	jle	<addr>
               	movl	%ecx, %eax
               	subl	%esi, %eax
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
               	imull	$0xa, %edx, %edi
               	subl	%edi, %eax
               	addl	%eax, %ecx
               	cmpl	%esi, %ecx
               	jg	<addr>
               	movq	%rdx, %rax
               	testl	%eax, %eax
               	jg	<addr>
               	nopl	(%rax,%rax)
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
               	addl	%edi, %eax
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
               	addl	$0x2, %eax
               	addl	$0x4, %eax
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
               	leal	0x64(%r13), %r15d
               	leal	(%r13,%r13,2), %eax
               	leal	0x1(%rax), %r14d
               	jmp	<addr>
               	incl	%r12d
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
               	andl	%edx, %ecx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	movl	%ecx, %edx
               	andl	%r15d, %edx
               	notl	%ecx
               	orl	%ecx, %edx
               	cmpl	%edx, %eax
               	je	<addr>
               	movl	$0x1, %ebx
               	nopw	(%rax,%rax)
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
               	orl	%edx, %ecx
               	leal	0xc8(%r12), %edx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	andl	%ecx, %edx
               	notl	%ecx
               	andl	$-0x2, %ecx
               	orl	%ecx, %edx
               	cmpl	%edx, %eax
               	je	<addr>
               	movl	$0x2, %ebx
               	cmpl	$0x3, %r13d
               	setl	%al
               	movzbq	%al, %rax
               	cmpl	$0x7, %r12d
               	setl	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	leal	(%r14,%r12), %ecx
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	negl	%eax
               	andl	%eax, %ecx
               	notl	%eax
               	andl	%r14d, %eax
               	movl	%ecx, %ebp
               	orl	%eax, %ebp
               	nop
               	testl	%ebx, %ebx
               	jne	<addr>
               	movq	%r13, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	cmpl	%ebp, %eax
               	je	<addr>
               	movl	$0x3, %ebx
               	jmp	<addr>
               	incl	%r13d
               	cmpl	$0x6, %r13d
               	jl	<addr>
               	xorl	%r15d, %r15d
               	movl	%r15d, %r13d
               	andl	$0x4, %r13d
               	movl	%r15d, %r14d
               	andl	$0x2, %r14d
               	movl	%r15d, %r12d
               	andl	$0x1, %r12d
               	testl	%ebx, %ebx
               	jne	<addr>
               	movq	%r13, %rdi
               	movq	%r12, %rdx
               	movq	%r14, %rsi
               	callq	<addr>
               	testl	%r14d, %r14d
               	setne	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	movl	%ecx, %edx
               	andl	$0x1, %edx
               	notl	%ecx
               	andl	$0x2, %ecx
               	orl	%ecx, %edx
               	testl	%r12d, %r12d
               	setne	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	movl	%ecx, %esi
               	andl	$0x3, %esi
               	notl	%ecx
               	andl	$0x4, %ecx
               	orl	%ecx, %esi
               	testl	%r13d, %r13d
               	setne	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	andl	%ecx, %edx
               	notl	%ecx
               	andl	%esi, %ecx
               	orl	%ecx, %edx
               	cmpl	%edx, %eax
               	je	<addr>
               	movl	$0x5, %ebx
               	movq	$-0x1, %r12
               	jmp	<addr>
               	incl	%r12d
               	cmpl	$0x8, %r12d
               	jge	<addr>
               	testl	%r12d, %r12d
               	setge	%al
               	movzbq	%al, %rax
               	cmpl	$0x5, %r12d
               	setle	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	leal	0xa(%r12), %ecx
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	negl	%eax
               	andl	%eax, %ecx
               	notl	%eax
               	andl	$0x13, %eax
               	movl	%ecx, %ebp
               	orl	%eax, %ebp
               	testl	%ebx, %ebx
               	jne	<addr>
               	movq	%r13, %rdi
               	movq	%r12, %rdx
               	movq	%r14, %rsi
               	nop
               	callq	<addr>
               	testl	%r13d, %r13d
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%r14d, %r14d
               	setne	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %ecx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	andl	%ebp, %ecx
               	addl	%r13d, %ecx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x6, %ebx
               	jmp	<addr>
               	incl	%r15d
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
               	leal	0x4(%rax), %edi
               	movl	%esi, %ecx
               	negl	%ecx
               	andl	%ecx, %edi
               	addl	%edi, %edx
               	leal	0x4(%rdx), %edi
               	leal	0x5(%rax), %edx
               	andl	%ecx, %edx
               	addl	%edi, %edx
               	addl	$0x5, %edx
               	leal	0x6(%rax), %edi
               	andl	%edi, %ecx
               	addl	%edx, %ecx
               	leal	0x6(%rcx), %edx
               	movl	%esi, %ecx
               	negl	%ecx
               	andl	$0x7, %ecx
               	addl	%ecx, %edx
               	cmpl	$0x3, %eax
               	setl	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	movl	%ecx, %esi
               	andl	$0x8, %esi
               	addl	%esi, %edx
               	andl	$0x9, %ecx
               	addl	%ecx, %edx
               	incl	%eax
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
               	imull	$0xa, %edx, %esi
               	subl	%esi, %eax
               	addl	%eax, %ecx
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
               	imull	$0xa, %edx, %esi
               	subl	%esi, %eax
               	addl	%eax, %ecx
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
               	imull	$0xa, %edx, %esi
               	subl	%esi, %eax
               	addl	%eax, %ecx
               	cmpl	$0x1, %ecx
               	jg	<addr>
               	movq	%rdx, %rax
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
