
subscripts_that_wrap.x64:	file format elf64-x86-64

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

<add_u>:
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%eax, %eax
               	movl	%edi, %r9d
               	cmpl	$0x40, %r9d
               	setae	%r11b
               	movzbq	%r11b, %r11
               	movl	%esi, %ebx
               	movabsq	$0x100000000, %r10      # imm = 0x100000000
               	subq	%rbx, %r10
               	cmpq	%r9, %r10
               	cmovaeq	%r9, %r10
               	movl	%edx, %ebp
               	movabsq	$0x100000000, %r9       # imm = 0x100000000
               	subq	%rbp, %r9
               	cmpq	%r10, %r9
               	cmovaeq	%r10, %r9
               	cmpq	$0x40, %r9
               	setae	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r11
               	testq	%r11, %r11
               	je	<addr>
               	andq	$-0x20, %r9
               	leaq	(%rcx,%rbx), %r11
               	leaq	(%r8,%rbp), %rbx
               	leaq	(%r11,%r9), %r10
               	leaq	(%rbx,%r9), %rbp
               	cmpq	%rbx, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r11, %rbp
               	setbe	%bpl
               	movzbq	%bpl, %rbp
               	orq	%rbp, %r10
               	testq	%r10, %r10
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%r11,%rax), %r10
               	vmovups	(%r10), %ymm0
               	vpaddb	(%rbx,%rax), %ymm0, %ymm0
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%r9, %rax
               	cmpl	%edi, %eax
               	jae	<addr>
               	leal	(%rax,%rsi), %r9d
               	movzbq	(%rcx,%r9), %r10
               	leal	(%rax,%rdx), %r11d
               	movzbq	(%r8,%r11), %r11
               	addl	%r11d, %r10d
               	movb	%r10b, (%rcx,%r9)
               	incl	%eax
               	cmpl	%edi, %eax
               	jb	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq

<add_s>:
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	setge	%r11b
               	movzbq	%r11b, %r11
               	movslq	%esi, %rbx
               	movl	$0x80000000, %r9d       # imm = 0x80000000
               	subq	%rbx, %r9
               	cmpq	%rdi, %r9
               	movq	%rdi, %r10
               	cmovbq	%r9, %r10
               	movslq	%edx, %rbp
               	movl	$0x80000000, %r9d       # imm = 0x80000000
               	subq	%rbp, %r9
               	cmpq	%r10, %r9
               	cmovaeq	%r10, %r9
               	cmpq	$0x40, %r9
               	setae	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r11
               	testq	%r11, %r11
               	je	<addr>
               	andq	$-0x20, %r9
               	leaq	(%rcx,%rbx), %r11
               	leaq	(%r8,%rbp), %rbx
               	leaq	(%r11,%r9), %r10
               	leaq	(%rbx,%r9), %rbp
               	cmpq	%rbx, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r11, %rbp
               	setbe	%bpl
               	movzbq	%bpl, %rbp
               	orq	%rbp, %r10
               	testq	%r10, %r10
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%r11,%rax), %r10
               	vmovups	(%r10), %ymm0
               	vpaddb	(%rbx,%rax), %ymm0, %ymm0
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%r9, %rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leal	(%rax,%rsi), %r9d
               	movslq	%r9d, %r9
               	movzbq	(%rcx,%r9), %r10
               	leal	(%rax,%rdx), %r11d
               	movslq	%r11d, %r11
               	movzbq	(%r8,%r11), %r11
               	addl	%r11d, %r10d
               	movb	%r10b, (%rcx,%r9)
               	incl	%eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq

<add_from>:
               	movl	%edi, %eax
               	cmpl	%esi, %eax
               	jae	<addr>
               	leal	%cs:(%rax,%rdx), %edi
               	movzbq	(%rcx,%rdi), %r9
               	movzbq	(%r8,%rax), %r10
               	addl	%r10d, %r9d
               	movb	%r9b, (%rcx,%rdi)
               	incq	%rax
               	cmpl	%esi, %eax
               	jb	<addr>
               	retq

<sum_long>:
               	xorl	%eax, %eax
               	cmpq	$0x40, %rdi
               	setge	%r8b
               	movzbq	%r8b, %r8
               	movl	%esi, %r9d
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	subq	%r9, %rcx
               	cmpq	%rdi, %rcx
               	cmovaeq	%rdi, %rcx
               	cmpq	$0x40, %rcx
               	setae	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	movq	%rcx, %rax
               	andq	$-0x20, %rax
               	leaq	(%rdx,%r9), %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%r8,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpsadbw	%ymm1, %ymm2, %ymm2
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	vzeroupper
               	cmpq	%rdi, %rax
               	jge	<addr>
               	leal	%cs:(%rax,%rsi), %r8d
               	movzbq	(%rdx,%r8), %r8
               	addl	%r8d, %ecx
               	incq	%rax
               	cmpq	%rdi, %rax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>

<down_one>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jae	<addr>
               	leal	(%rax,%rsi), %ecx
               	leal	0x1(%rcx), %r8d
               	movzbq	(%rdx,%r8), %r8
               	movb	%r8b, (%rdx,%rcx)
               	incl	%eax
               	cmpl	%edi, %eax
               	jb	<addr>
               	retq

<up_one>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jae	<addr>
               	leal	(%rax,%rsi), %ecx
               	leal	0x1(%rcx), %r8d
               	movzbq	(%rdx,%rcx), %rcx
               	movb	%cl, (%rdx,%r8)
               	incl	%eax
               	cmpl	%edi, %eax
               	jb	<addr>
               	retq

<check>:
               	subq	$0x30, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rdx, 0x30(%rsp)
               	movq	%rsi, %rbp
               	xorl	%eax, %eax
               	movl	%ebx, %r14d
               	negl	%r14d
               	leal	0x190(%r14), %r10d
               	movq	%r10, 0x38(%rsp)
               	movl	$0x80000000, %r8d       # imm = 0x80000000
               	leaq	<rip>, %r9 # <addr>
               	jmp	<addr>
               	imull	$0x7, %eax, %edi
               	movq	%rax, %r10
               	shrq	$0x3, %r10
               	addl	%r10d, %edi
               	andl	$0xff, %edi
               	movb	%dil, (%rcx)
               	movb	%dil, (%r9,%rax)
               	incq	%rax
               	cmpl	$0x320, %eax            # imm = 0x320
               	jae	<addr>
               	movl	%eax, %ecx
               	subl	%ebx, %ecx
               	cmpl	%r8d, %ecx
               	jae	<addr>
               	movq	<rip>, %rsi # <addr>
               	addq	%rsi, %rcx
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	addq	%rsi, %rcx
               	jmp	<addr>
               	movq	%r14, %rsi
               	movq	%rbp, %r8
               	movq	%rbp, %rcx
               	movl	$0xc8, %edi
               	movq	0x38(%rsp), %rdx
               	callq	<addr>
               	movl	$0xc0, %eax
               	leaq	<rip>, %r8 # <addr>
               	xorl	%ecx, %ecx
               	leaq	(%r8,%rcx), %rdi
               	vmovups	(%rdi), %ymm0
               	vpaddb	0x190(%rdi), %ymm0, %ymm0
               	vmovups	%ymm0, (%rdi)
               	addq	$0x20, %rcx
               	cmpq	$0xc0, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0xc8, %eax
               	jge	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movzbq	(%rcx,%rax), %rdi
               	movzbq	0x190(%rcx,%rax), %r8
               	addl	%r8d, %edi
               	movb	%dil, (%rcx,%rax)
               	incq	%rax
               	cmpl	$0xc8, %eax
               	jl	<addr>
               	movl	$0x80000000, %edi       # imm = 0x80000000
               	leaq	<rip>, %r8 # <addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movzbq	(%rcx), %rcx
               	movb	%cl, (%r8,%rax)
               	incq	%rax
               	cmpl	$0x320, %eax            # imm = 0x320
               	jae	<addr>
               	movl	%eax, %ecx
               	subl	%ebx, %ecx
               	cmpl	%edi, %ecx
               	jae	<addr>
               	movq	<rip>, %rsi # <addr>
               	addq	%rsi, %rcx
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	addq	%rsi, %rcx
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x320, %edx            # imm = 0x320
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	movq	%r14, %rdx
               	movq	%rbp, %r8
               	movq	%rbp, %rcx
               	movl	$0xc8, %edi
               	movq	0x38(%rsp), %rsi
               	callq	<addr>
               	movl	$0xc0, %eax
               	leaq	<rip>, %rsi # <addr>
               	xorl	%ecx, %ecx
               	leaq	(%rsi,%rcx), %rdi
               	vmovups	0x190(%rdi), %ymm0
               	vpaddb	(%rdi), %ymm0, %ymm0
               	vmovups	%ymm0, 0x190(%rdi)
               	addq	$0x20, %rcx
               	cmpq	$0xc0, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0xc8, %eax
               	jge	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movzbq	0x190(%rcx,%rax), %rsi
               	movzbq	(%rcx,%rax), %rdi
               	addl	%edi, %esi
               	movb	%sil, 0x190(%rcx,%rax)
               	incq	%rax
               	cmpl	$0xc8, %eax
               	jl	<addr>
               	movl	$0x80000000, %esi       # imm = 0x80000000
               	leaq	<rip>, %rdi # <addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movzbq	(%rcx), %rcx
               	movb	%cl, (%rdi,%rax)
               	incq	%rax
               	cmpl	$0x320, %eax            # imm = 0x320
               	jae	<addr>
               	movl	%eax, %ecx
               	subl	%ebx, %ecx
               	cmpl	%esi, %ecx
               	jae	<addr>
               	movq	<rip>, %r8 # <addr>
               	addq	%r8, %rcx
               	jmp	<addr>
               	movq	<rip>, %r8 # <addr>
               	addq	%r8, %rcx
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x320, %edx            # imm = 0x320
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	cmpl	$0x3, %ebx
               	jb	<addr>
               	movq	%rbp, %rcx
               	movq	%rbp, %r8
               	movl	$0x3, %edi
               	movl	$0xc8, %esi
               	movq	0x38(%rsp), %rdx
               	callq	<addr>
               	movl	$0x3, %eax
               	movl	$0xc5, %ecx
               	leal	0x3(%rbx), %edx
               	movl	%edx, %r9d
               	movabsq	$0x100000000, %rdi      # imm = 0x100000000
               	subq	%r9, %rdi
               	cmpq	$0xc5, %rdi
               	cmovaeq	%rcx, %rdi
               	cmpq	$0x40, %rdi
               	setae	%sil
               	movzbq	%sil, %rsi
               	leaq	<rip>, %rcx # <addr>
               	testb	$0x1, %sil
               	je	<addr>
               	andq	$-0x20, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	0x3(%rsi), %rdx
               	leaq	0x190(%rdx), %r8
               	addq	%rsi, %r9
               	leaq	(%r8,%rdi), %rdx
               	leaq	(%r9,%rdi), %r10
               	cmpq	%r9, %rdx
               	setbe	%sil
               	movzbq	%sil, %rsi
               	cmpq	%r8, %r10
               	setbe	%dl
               	movzbq	%dl, %rdx
               	orq	%rdx, %rsi
               	testq	%rsi, %rsi
               	je	<addr>
               	leaq	%cs:0x3(%rdi), %rax
               	xorl	%esi, %esi
               	leaq	(%r8,%rsi), %r10
               	vmovups	(%r10), %ymm0
               	vpaddb	(%r9,%rsi), %ymm0, %ymm0
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rsi
               	cmpq	%rdi, %rsi
               	jne	<addr>
               	vzeroupper
               	cmpl	$0xc8, %eax
               	jge	<addr>
               	movzbq	0x190(%rcx,%rax), %rsi
               	leal	(%rax,%rbx), %edi
               	movzbq	(%rcx,%rdi), %rdi
               	addl	%edi, %esi
               	movb	%sil, 0x190(%rcx,%rax)
               	incq	%rax
               	cmpl	$0xc8, %eax
               	jl	<addr>
               	movl	$0x80000000, %esi       # imm = 0x80000000
               	leaq	<rip>, %rdi # <addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movzbq	(%rcx), %rcx
               	movb	%cl, (%rdi,%rax)
               	incq	%rax
               	cmpl	$0x320, %eax            # imm = 0x320
               	jae	<addr>
               	movl	%eax, %ecx
               	subl	%ebx, %ecx
               	cmpl	%esi, %ecx
               	jae	<addr>
               	movq	<rip>, %r8 # <addr>
               	addq	%r8, %rcx
               	jmp	<addr>
               	movq	<rip>, %r8 # <addr>
               	addq	%r8, %rcx
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x320, %edx            # imm = 0x320
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rcx,%rax), %rsi
               	vmovups	(%rsi), %ymm2
               	vpsadbw	%ymm1, %ymm2, %ymm2
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x320, %rax            # imm = 0x320
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	movq	%rcx, 0x28(%rsp)
               	movq	%r14, %rsi
               	movq	%rbp, %rdx
               	movl	$0x320, %edi            # imm = 0x320
               	callq	<addr>
               	movq	0x28(%rsp), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	movq	%r14, %rsi
               	movq	%rbp, %rdx
               	movl	$0xc8, %edi
               	callq	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movzbq	0x1(%rcx,%rax), %rsi
               	movb	%sil, (%rcx,%rax)
               	movzbq	0x2(%rcx,%rax), %rsi
               	movb	%sil, 0x1(%rcx,%rax)
               	movzbq	0x3(%rcx,%rax), %rsi
               	movb	%sil, 0x2(%rcx,%rax)
               	leaq	0x4(%rax), %rsi
               	movzbq	0x4(%rcx,%rax), %rdi
               	movb	%dil, 0x3(%rcx,%rax)
               	movq	%rsi, %rax
               	cmpl	$0xc8, %eax
               	jl	<addr>
               	movl	$0x80000000, %esi       # imm = 0x80000000
               	leaq	<rip>, %rdi # <addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movzbq	(%rcx), %rcx
               	movb	%cl, (%rdi,%rax)
               	incq	%rax
               	cmpl	$0x320, %eax            # imm = 0x320
               	jae	<addr>
               	movl	%eax, %ecx
               	subl	%ebx, %ecx
               	cmpl	%esi, %ecx
               	jae	<addr>
               	movq	<rip>, %r8 # <addr>
               	addq	%r8, %rcx
               	jmp	<addr>
               	movq	<rip>, %r8 # <addr>
               	addq	%r8, %rcx
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x320, %edx            # imm = 0x320
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	movq	%r14, %rsi
               	movq	%rbp, %rdx
               	movl	$0xc8, %edi
               	callq	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movzbq	(%rcx,%rax), %rsi
               	movb	%sil, 0x1(%rcx,%rax)
               	movb	%sil, 0x2(%rcx,%rax)
               	movb	%sil, 0x3(%rcx,%rax)
               	leaq	0x4(%rax), %rdi
               	movb	%sil, 0x4(%rcx,%rax)
               	movq	%rdi, %rax
               	cmpl	$0xc8, %eax
               	jl	<addr>
               	movl	$0x80000000, %esi       # imm = 0x80000000
               	leaq	<rip>, %rdi # <addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movzbq	(%rcx), %rcx
               	movb	%cl, (%rdi,%rax)
               	incq	%rax
               	cmpl	$0x320, %eax            # imm = 0x320
               	jae	<addr>
               	movl	%eax, %ecx
               	subl	%ebx, %ecx
               	cmpl	%esi, %ecx
               	jae	<addr>
               	movq	<rip>, %rdx # <addr>
               	addq	%rdx, %rcx
               	jmp	<addr>
               	movq	<rip>, %rdx # <addr>
               	addq	%rdx, %rcx
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x320, %edx            # imm = 0x320
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	movl	$0x80000000, %edi       # imm = 0x80000000
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	imull	$0x7, %eax, %esi
               	movq	%rax, %r8
               	shrq	$0x3, %r8
               	addl	%r8d, %esi
               	andl	$0xff, %esi
               	movb	%sil, (%rcx)
               	movb	%sil, (%rdx,%rax)
               	incq	%rax
               	cmpl	$0x320, %eax            # imm = 0x320
               	jae	<addr>
               	movl	%eax, %ecx
               	subl	%ebx, %ecx
               	cmpl	%edi, %ecx
               	jae	<addr>
               	movq	<rip>, %rsi # <addr>
               	addq	%rsi, %rcx
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	addq	%rsi, %rcx
               	jmp	<addr>
               	movl	%edi, %esi
               	subl	%ebx, %esi
               	movl	%edi, %edx
               	addl	0x38(%rsp), %edx
               	movl	$0xc8, %edi
               	movq	0x30(%rsp), %rcx
               	movq	0x30(%rsp), %r8
               	callq	<addr>
               	movl	$0xc0, %eax
               	leaq	<rip>, %rsi # <addr>
               	xorl	%ecx, %ecx
               	leaq	(%rsi,%rcx), %rdx
               	vmovups	(%rdx), %ymm0
               	vpaddb	0x190(%rdx), %ymm0, %ymm0
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rcx
               	cmpq	$0xc0, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0xc8, %eax
               	jge	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movzbq	(%rcx,%rax), %rdx
               	movzbq	0x190(%rcx,%rax), %rsi
               	addl	%esi, %edx
               	movb	%dl, (%rcx,%rax)
               	incq	%rax
               	cmpl	$0xc8, %eax
               	jl	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movzbq	(%rcx), %rcx
               	movb	%cl, (%rsi,%rax)
               	incq	%rax
               	cmpl	$0x320, %eax            # imm = 0x320
               	jae	<addr>
               	movl	%eax, %ecx
               	subl	%ebx, %ecx
               	cmpl	%edx, %ecx
               	jae	<addr>
               	movq	<rip>, %rdi # <addr>
               	addq	%rdi, %rcx
               	jmp	<addr>
               	movq	<rip>, %rdi # <addr>
               	addq	%rdi, %rcx
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x320, %edx            # imm = 0x320
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq

<main>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	xorl	%edi, %edi
               	movabsq	$0x100010000, %rsi      # imm = 0x100010000
               	xorl	%edx, %edx
               	movl	$0x4022, %ecx           # imm = 0x4022
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movq	%rbx, %rdi
               	movl	$0x10000, %esi          # imm = 0x10000
               	movl	$0x3, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movabsq	$0x100000000, %rdi      # imm = 0x100000000
               	addq	%rbx, %rdi
               	movl	$0x10000, %eax          # imm = 0x10000
               	subq	%rax, %rdi
               	movl	$0x20000, %esi          # imm = 0x20000
               	movl	$0x3, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movq	%rbx, <rip> # <addr>
               	movq	%rbx, <rip> # <addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	xorl	%edi, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rdx # <addr>
               	movl	(%rdx,%rax,4), %esi
               	movq	%rcx, 0x18(%rsp)
               	movq	%rcx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movq	0x18(%rsp), %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0x1, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0x3, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0xf, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0x10, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0x1f, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x5, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0x21, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x6, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0x40, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0x41, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x8, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0x64, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x9, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0x7f, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xa, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0x80, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0xc7, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0xc8, %edi
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xd, %eax
               	jmp	<addr>
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	addq	%rbx, %rdx
               	movq	%rbx, %rsi
               	movl	$0x1f4, %edi            # imm = 0x1F4
               	callq	<addr>
               	movslq	%eax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xe, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
