
index_from_a_wrapped_int.x64:	file format elf64-x86-64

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

<quotient>:
               	movl	%edx, %eax
               	cltd
               	idivl	%ecx
               	movslq	%eax, %rdx
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	movq	%rdx, %r8
               	shlq	$0x2, %r8
               	addq	%rsi, %r8
               	movq	%rdx, %r9
               	shlq	$0x2, %r9
               	addq	%rdi, %r9
               	leaq	0x100(%r9), %r10
               	leaq	0x100(%r8), %r11
               	cmpq	%r8, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r9, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	testq	%r10, %r10
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%r8,%rax), %r10
               	vmovups	(%r10), %ymm0
               	vpaddd	<rip>, %ymm0, %ymm0
               	leaq	(%r9,%rax), %r10
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rax
               	cmpq	$0x100, %rax            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	leal	(%rdx,%rax), %ecx
               	movslq	%ecx, %rcx
               	movl	(%rsi,%rcx,4), %r8d
               	incl	%r8d
               	movl	%r8d, (%rdi,%rcx,4)
               	incl	%eax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	retq

<remainder_>:
               	movq	%rdx, %r8
               	movl	%r8d, %eax
               	cltd
               	idivl	%ecx
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	movq	%rdx, %r8
               	shlq	$0x2, %r8
               	addq	%rsi, %r8
               	movq	%rdx, %r9
               	shlq	$0x2, %r9
               	addq	%rdi, %r9
               	leaq	0x100(%r9), %r10
               	leaq	0x100(%r8), %r11
               	cmpq	%r8, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r9, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	testq	%r10, %r10
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%r8,%rax), %r10
               	vmovups	(%r10), %ymm0
               	vpaddd	<rip>, %ymm0, %ymm0
               	leaq	(%r9,%rax), %r10
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rax
               	cmpq	$0x100, %rax            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	leal	(%rdx,%rax), %ecx
               	movslq	%ecx, %rcx
               	movl	(%rsi,%rcx,4), %r8d
               	incl	%r8d
               	movl	%r8d, (%rdi,%rcx,4)
               	incl	%eax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	retq

<loaded>:
               	movl	(%rdx), %eax
               	movslq	%eax, %rdx
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	movq	%rdx, %r8
               	shlq	$0x2, %r8
               	addq	%rsi, %r8
               	movq	%rdx, %r9
               	shlq	$0x2, %r9
               	addq	%rdi, %r9
               	leaq	0x100(%r9), %r10
               	leaq	0x100(%r8), %r11
               	cmpq	%r8, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r9, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	testq	%r10, %r10
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%r8,%rax), %r10
               	vmovups	(%r10), %ymm0
               	vpaddd	<rip>, %ymm0, %ymm0
               	leaq	(%r9,%rax), %r10
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rax
               	cmpq	$0x100, %rax            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	leal	(%rdx,%rax), %ecx
               	movslq	%ecx, %rcx
               	movl	(%rsi,%rcx,4), %r8d
               	incl	%r8d
               	movl	%r8d, (%rdi,%rcx,4)
               	incl	%eax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	retq

<product>:
               	imull	%ecx, %edx
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	movq	%rdx, %r8
               	shlq	$0x2, %r8
               	addq	%rsi, %r8
               	movq	%rdx, %r9
               	shlq	$0x2, %r9
               	addq	%rdi, %r9
               	leaq	0x100(%r9), %r10
               	leaq	0x100(%r8), %r11
               	cmpq	%r8, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r9, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	testq	%r10, %r10
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%r8,%rax), %r10
               	vmovups	(%r10), %ymm0
               	vpaddd	<rip>, %ymm0, %ymm0
               	leaq	(%r9,%rax), %r10
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rax
               	cmpq	$0x100, %rax            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	leal	(%rdx,%rax), %ecx
               	movslq	%ecx, %rcx
               	movl	(%rsi,%rcx,4), %r8d
               	incl	%r8d
               	movl	%r8d, (%rdi,%rcx,4)
               	incl	%eax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	retq

<truncated>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	movq	%rdx, %r8
               	shlq	$0x2, %r8
               	addq	%rsi, %r8
               	movq	%rdx, %r9
               	shlq	$0x2, %r9
               	addq	%rdi, %r9
               	leaq	0x100(%r9), %r10
               	leaq	0x100(%r8), %r11
               	cmpq	%r8, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r9, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	testq	%r10, %r10
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%r8,%rax), %r10
               	vmovups	(%r10), %ymm0
               	vpaddd	<rip>, %ymm0, %ymm0
               	leaq	(%r9,%rax), %r10
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rax
               	cmpq	$0x100, %rax            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	leal	(%rdx,%rax), %ecx
               	movslq	%ecx, %rcx
               	movl	(%rsi,%rcx,4), %r8d
               	incl	%r8d
               	movl	%r8d, (%rdi,%rcx,4)
               	incl	%eax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	retq

<next>:
               	pushq	%rbx
               	imull	%ecx, %edx
               	leal	0x1(%rdx), %eax
               	movslq	%eax, %rcx
               	xorl	%eax, %eax
               	movl	$0x40, %edx
               	movq	%rcx, %r8
               	shlq	$0x2, %r8
               	addq	%rsi, %r8
               	subq	$0x4, %r8
               	movq	%rcx, %r9
               	shlq	$0x2, %r9
               	leaq	(%rdi,%r9), %r10
               	leaq	0x100(%r10), %r9
               	leaq	0x100(%r8), %r11
               	cmpq	%r8, %r9
               	setbe	%bl
               	movzbq	%bl, %rbx
               	cmpq	%r10, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	leal	-0x1(%rcx), %r9d
               	orq	%r11, %rbx
               	testq	%rbx, %rbx
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	%cs:(%r8,%rax), %r11
               	vmovups	(%r11), %ymm0
               	vpaddd	<rip>, %ymm0, %ymm0
               	leaq	(%r10,%rax), %r11
               	vmovups	%ymm0, (%r11)
               	addq	$0x20, %rax
               	cmpq	$0x100, %rax            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	movq	%rdx, %rax
               	jmp	<addr>
               	leal	(%rcx,%rax), %edx
               	movslq	%edx, %rdx
               	leal	(%r9,%rax), %r8d
               	movslq	%r8d, %r8
               	movl	(%rsi,%r8,4), %r8d
               	incl	%r8d
               	movl	%r8d, (%rdi,%rdx,4)
               	incl	%eax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	popq	%rbx
               	retq

<scaled>:
               	imull	%ecx, %edx
               	imull	$-0x2, %edx, %eax
               	movslq	%eax, %rdx
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	movq	%rdx, %r8
               	shlq	$0x2, %r8
               	addq	%rsi, %r8
               	movq	%rdx, %r9
               	shlq	$0x2, %r9
               	addq	%rdi, %r9
               	leaq	0x100(%r9), %r10
               	leaq	0x100(%r8), %r11
               	cmpq	%r8, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r9, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	testq	%r10, %r10
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%r8,%rax), %r10
               	vmovups	(%r10), %ymm0
               	vpaddd	<rip>, %ymm0, %ymm0
               	leaq	(%r9,%rax), %r10
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rax
               	cmpq	$0x100, %rax            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	leal	(%rdx,%rax), %ecx
               	movslq	%ecx, %rcx
               	movl	(%rsi,%rcx,4), %r8d
               	incl	%r8d
               	movl	%r8d, (%rdi,%rcx,4)
               	incl	%eax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	retq

<masked>:
               	pushq	%rbx
               	imull	%ecx, %edx
               	andq	$0xff, %rdx
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	movq	%rdx, %r8
               	shlq	$0x2, %r8
               	addq	%rsi, %r8
               	leaq	-0x400(%r8), %r9
               	movq	%rdx, %r8
               	shlq	$0x2, %r8
               	addq	%rdi, %r8
               	leaq	-0x400(%r8), %r10
               	leaq	0x100(%r10), %r8
               	leaq	0x100(%r9), %r11
               	cmpq	%r9, %r8
               	setbe	%bl
               	movzbq	%bl, %rbx
               	cmpq	%r10, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	leaq	-0x100(%rdx), %r8
               	orq	%r11, %rbx
               	testq	%rbx, %rbx
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%r9,%rax), %rdx
               	vmovups	(%rdx), %ymm0
               	vpaddd	<rip>, %ymm0, %ymm0
               	leaq	(%r10,%rax), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rax
               	cmpq	$0x100, %rax            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	leaq	(%r8,%rax), %rcx
               	movl	(%rsi,%rcx,4), %edx
               	incl	%edx
               	movl	%edx, (%rdi,%rcx,4)
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	popq	%rbx
               	retq

<started>:
               	imull	%ecx, %edx
               	movslq	%edx, %rax
               	movl	$0x3d, %ecx
               	cmpl	$0x3d, %eax
               	setl	%dl
               	movzbq	%dl, %rdx
               	subq	%rax, %rcx
               	cmpq	$0x10, %rcx
               	setae	%r8b
               	movzbq	%r8b, %r8
               	andq	%r8, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	andq	$-0x8, %rcx
               	movq	%rcx, %rdx
               	shlq	$0x2, %rdx
               	movq	%rax, %r9
               	shlq	$0x2, %r9
               	leaq	(%rsi,%r9), %r8
               	addq	%rdi, %r9
               	leaq	(%r9,%rdx), %r10
               	leaq	(%r8,%rdx), %r11
               	cmpq	%r8, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r9, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	testq	%r10, %r10
               	je	<addr>
               	addq	%rcx, %rax
               	xorl	%ecx, %ecx
               	leaq	(%r8,%rcx), %r10
               	vmovups	(%r10), %ymm0
               	vpaddd	<rip>, %ymm0, %ymm0
               	leaq	(%r9,%rcx), %r10
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x3d, %eax
               	jge	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	incl	%ecx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x3d, %eax
               	jl	<addr>
               	retq

<bounded>:
               	movq	$-0x43, %rax
               	imull	%ecx, %edx
               	cmpl	%edx, %eax
               	jge	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	incl	%ecx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<narrow>:
               	imull	%esi, %esi
               	movswq	%si, %rax
               	shlq	%rax
               	leaq	(%rdi,%rax), %rcx
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x1, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x2, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x3, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x4, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x5, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x6, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x7, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x0, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x1, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x2, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x3, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x4, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x5, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x6, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x7, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm0, (%rdx)
               	vpaddw	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x80, %rax
               	jne	<addr>
               	vzeroupper
               	retq

<widened>:
               	imull	%esi, %edi
               	leal	-0xa(%rdi), %eax
               	movslq	%eax, %rax
               	incq	%rax
               	xorl	%ecx, %ecx
               	movabsq	$0x100000001b3, %rdi    # imm = 0x100000001B3
               	movzbq	(%rdx,%rcx), %rsi
               	xorq	%rax, %rsi
               	imulq	%rdi, %rsi
               	movzbq	0x1(%rdx,%rcx), %rax
               	xorq	%rax, %rsi
               	imulq	%rdi, %rsi
               	movzbq	0x2(%rdx,%rcx), %rax
               	xorq	%rax, %rsi
               	imulq	%rdi, %rsi
               	movzbq	0x3(%rdx,%rcx), %rax
               	xorq	%rax, %rsi
               	movq	%rsi, %rax
               	imulq	%rdi, %rax
               	addq	$0x4, %rcx
               	cmpl	$0x40, %ecx
               	jl	<addr>
               	retq

<main>:
               	subq	$0x28, %rsp
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	leaq	<rip>, %rcx # <addr>
               	leaq	0x190(%rcx), %rdi
               	movl	$0xfffffffd, 0x18(%rsp) # imm = 0xFFFFFFFD
               	xorl	%eax, %eax
               	vpbroadcastq	<rip>, %ymm0
               	movabsq	$0x300000002, %rdx      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rdx      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rdx      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpaddd	<rip>, %ymm0, %ymm1
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm1, (%rdx)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x400, %rax            # imm = 0x400
               	jne	<addr>
               	vzeroupper
               	xchgq	%rsi, %rdi
               	movq	$-0x6, %rdx
               	movl	$0x2, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r11 # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rsi
               	movq	%rcx, %rdx
               	cmpl	$0x61, %eax
               	jl	<addr>
               	cmpl	$0xa1, %eax
               	jge	<addr>
               	movl	%cs:(%r11,%rax,4), %r8d
               	incl	%r8d
               	addl	%r8d, %edx
               	movl	(%rdi,%rax,4), %r8d
               	addl	%r8d, %esi
               	testl	%r8d, %r8d
               	setne	%r8b
               	movzbq	%r8b, %r8
               	cmpl	$0xa1, %eax
               	setl	%r9b
               	movzbq	%r9b, %r9
               	cmpl	$0x61, %eax
               	cmovlq	%rcx, %r9
               	cmpl	%r9d, %r8d
               	je	<addr>
               	jmp	<addr>
               	movq	%rcx, %r8
               	jmp	<addr>
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	cmpl	%edx, %esi
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	movq	$-0x7, %rdx
               	movl	$0x4, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r11 # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rsi
               	movq	%rcx, %rdx
               	cmpl	$0x61, %eax
               	jl	<addr>
               	cmpl	$0xa1, %eax
               	jge	<addr>
               	movl	(%r11,%rax,4), %r8d
               	incl	%r8d
               	addl	%r8d, %edx
               	movl	(%rdi,%rax,4), %r8d
               	addl	%r8d, %esi
               	testl	%r8d, %r8d
               	setne	%r8b
               	movzbq	%r8b, %r8
               	cmpl	$0xa1, %eax
               	setl	%r9b
               	movzbq	%r9b, %r9
               	cmpl	$0x61, %eax
               	cmovlq	%rcx, %r9
               	cmpl	%r9d, %r8d
               	je	<addr>
               	jmp	<addr>
               	movq	%rcx, %r8
               	jmp	<addr>
               	movl	%ecx, %cs:(%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	cmpl	%edx, %esi
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r11 # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rsi
               	movq	%rcx, %rdx
               	cmpl	$0x61, %eax
               	jl	<addr>
               	nopl	(%rax)
               	cmpl	$0xa1, %eax
               	jge	<addr>
               	movl	(%r11,%rax,4), %r8d
               	incl	%r8d
               	addl	%r8d, %edx
               	movl	(%rdi,%rax,4), %r8d
               	addl	%r8d, %esi
               	testl	%r8d, %r8d
               	setne	%r8b
               	movzbq	%r8b, %r8
               	cmpl	$0xa1, %eax
               	setl	%r9b
               	movzbq	%r9b, %r9
               	cmpl	$0x61, %eax
               	cmovlq	%rcx, %r9
               	cmpl	%r9d, %r8d
               	je	<addr>
               	jmp	<addr>
               	movq	%rcx, %r8
               	jmp	<addr>
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	cmpl	%edx, %esi
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	movl	$0x3, %edx
               	movl	$0xffffffff, %ecx       # imm = 0xFFFFFFFF
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r11 # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rsi
               	movq	%rcx, %rdx
               	cmpl	$0x61, %eax
               	jl	<addr>
               	cmpl	$0xa1, %eax
               	jge	<addr>
               	movl	(%r11,%rax,4), %r8d
               	incl	%r8d
               	addl	%r8d, %edx
               	movl	(%rdi,%rax,4), %r8d
               	addl	%r8d, %esi
               	testl	%r8d, %r8d
               	setne	%r8b
               	movzbq	%r8b, %r8
               	cmpl	$0xa1, %eax
               	setl	%r9b
               	movzbq	%r9b, %r9
               	cmpl	$0x61, %eax
               	cmovlq	%rcx, %r9
               	cmpl	%r9d, %r8d
               	je	<addr>
               	jmp	<addr>
               	movq	%rcx, %r8
               	jmp	<addr>
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	cmpl	%edx, %esi
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	movabsq	$0x2fffffffd, %rdx      # imm = 0x2FFFFFFFD
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rsi
               	movq	%rcx, %rdx
               	cmpl	$0x61, %eax
               	jl	<addr>
               	cmpl	$0xa1, %eax
               	jge	<addr>
               	movl	(%r9,%rax,4), %r8d
               	incl	%r8d
               	addl	%r8d, %edx
               	movl	(%rdi,%rax,4), %r8d
               	addl	%r8d, %esi
               	testl	%r8d, %r8d
               	setne	%r8b
               	movzbq	%r8b, %r8
               	cmpl	$0xa1, %eax
               	setl	%r10b
               	movzbq	%r10b, %r10
               	cmpl	$0x61, %eax
               	cmovlq	%rcx, %r10
               	cmpl	%r10d, %r8d
               	je	<addr>
               	jmp	<addr>
               	movq	%rcx, %r8
               	jmp	<addr>
               	movl	%ecx, %cs:(%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	cmpl	%edx, %esi
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x194(%rax), %rsi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	movl	$0x3, %edx
               	movl	$0xffffffff, %ecx       # imm = 0xFFFFFFFF
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rsi
               	movq	%rcx, %rdx
               	cmpl	$0x62, %eax
               	jl	<addr>
               	cmpl	$0xa2, %eax
               	jge	<addr>
               	movl	%cs:(%r9,%rax,4), %r8d
               	incl	%r8d
               	addl	%r8d, %edx
               	movl	(%rdi,%rax,4), %r8d
               	addl	%r8d, %esi
               	testl	%r8d, %r8d
               	setne	%r8b
               	movzbq	%r8b, %r8
               	cmpl	$0xa2, %eax
               	setl	%r10b
               	movzbq	%r10b, %r10
               	cmpl	$0x62, %eax
               	cmovlq	%rcx, %r10
               	cmpl	%r10d, %r8d
               	je	<addr>
               	jmp	<addr>
               	movq	%rcx, %r8
               	jmp	<addr>
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	cmpl	%edx, %esi
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	movl	$0x3, %edx
               	movl	$0xffffffff, %ecx       # imm = 0xFFFFFFFF
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rsi
               	movq	%rcx, %rdx
               	cmpl	$0x6a, %eax
               	jl	<addr>
               	cmpl	$0xaa, %eax
               	jge	<addr>
               	movl	(%r9,%rax,4), %r8d
               	incl	%r8d
               	addl	%r8d, %edx
               	movl	(%rdi,%rax,4), %r8d
               	addl	%r8d, %esi
               	testl	%r8d, %r8d
               	setne	%r8b
               	movzbq	%r8b, %r8
               	cmpl	$0xaa, %eax
               	setl	%r10b
               	movzbq	%r10b, %r10
               	cmpl	$0x6a, %eax
               	cmovlq	%rcx, %r10
               	cmpl	%r10d, %r8d
               	je	<addr>
               	jmp	<addr>
               	movq	%rcx, %r8
               	jmp	<addr>
               	movl	%ecx, %cs:(%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	cmpl	%edx, %esi
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	movl	$0x3, %edx
               	movl	$0xffffffff, %ecx       # imm = 0xFFFFFFFF
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rsi
               	movq	%rcx, %rdx
               	cmpl	$0x61, %eax
               	jl	<addr>
               	cmpl	$0xa1, %eax
               	jge	<addr>
               	movl	%cs:(%r9,%rax,4), %r8d
               	incl	%r8d
               	addl	%r8d, %edx
               	movl	(%rdi,%rax,4), %r8d
               	addl	%r8d, %esi
               	testl	%r8d, %r8d
               	setne	%r8b
               	movzbq	%r8b, %r8
               	cmpl	$0xa1, %eax
               	setl	%r10b
               	movzbq	%r10b, %r10
               	cmpl	$0x61, %eax
               	cmovlq	%rcx, %r10
               	cmpl	%r10d, %r8d
               	je	<addr>
               	jmp	<addr>
               	movq	%rcx, %r8
               	jmp	<addr>
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	cmpl	%edx, %esi
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	movl	$0x3, %edx
               	movl	$0xffffffff, %ecx       # imm = 0xFFFFFFFF
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rsi
               	movq	%rcx, %rdx
               	cmpl	$0x61, %eax
               	jl	<addr>
               	cmpl	$0xa1, %eax
               	jge	<addr>
               	movl	(%r9,%rax,4), %r8d
               	incl	%r8d
               	addl	%r8d, %edx
               	movl	(%rdi,%rax,4), %r8d
               	addl	%r8d, %esi
               	testl	%r8d, %r8d
               	setne	%r8b
               	movzbq	%r8b, %r8
               	cmpl	$0xa1, %eax
               	setl	%r10b
               	movzbq	%r10b, %r10
               	cmpl	$0x61, %eax
               	cmovlq	%rcx, %r10
               	cmpl	%r10d, %r8d
               	je	<addr>
               	jmp	<addr>
               	movq	%rcx, %r8
               	jmp	<addr>
               	movl	%ecx, %cs:(%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	cmpl	%edx, %esi
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x190(%rax), %rsi
               	movl	$0x3, %edx
               	movl	$0xffffffff, %ecx       # imm = 0xFFFFFFFF
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rsi
               	movq	%rcx, %rdx
               	cmpl	$0x21, %eax
               	jl	<addr>
               	cmpl	$0x61, %eax
               	jge	<addr>
               	movl	(%r9,%rax,4), %r8d
               	incl	%r8d
               	addl	%r8d, %edx
               	movl	(%rdi,%rax,4), %r8d
               	addl	%r8d, %esi
               	testl	%r8d, %r8d
               	setne	%r8b
               	movzbq	%r8b, %r8
               	cmpl	$0x61, %eax
               	setl	%r10b
               	movzbq	%r10b, %r10
               	cmpl	$0x21, %eax
               	cmovlq	%rcx, %r10
               	cmpl	%r10d, %r8d
               	je	<addr>
               	jmp	<addr>
               	movq	%rcx, %r8
               	jmp	<addr>
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	cmpl	%edx, %esi
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rsi # <addr>
               	leaq	0xc8(%rsi), %rdi
               	movq	%rsi, 0x8(%rsp)
               	movl	$0xffff, %esi           # imm = 0xFFFF
               	callq	<addr>
               	movq	0x8(%rsp), %rsi
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movswq	(%rsi,%rax,2), %rdi
               	cmpl	$0x65, %eax
               	jl	<addr>
               	cmpl	$0xa5, %eax
               	jge	<addr>
               	leal	%cs:-0x65(%rax), %edx
               	cmpl	%edx, %edi
               	je	<addr>
               	jmp	<addr>
               	movq	%rcx, %rdx
               	cmpl	%edx, %edi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	movq	$-0xc, %rdi
               	xorl	%eax, %eax
               	movabsq	$0x100000001b3, %rdx    # imm = 0x100000001B3
               	leaq	<rip>, %rsi # <addr>
               	movzbq	(%rsi,%rax), %rcx
               	xorq	%rdi, %rcx
               	imulq	%rdx, %rcx
               	movzbq	0x1(%rsi,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rdx, %rcx
               	movzbq	0x2(%rsi,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rdx, %rcx
               	movzbq	0x3(%rsi,%rax), %rdi
               	xorq	%rdi, %rcx
               	movq	%rcx, %rdi
               	imulq	%rdx, %rdi
               	addq	$0x4, %rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	movq	%rdi, 0x8(%rsp)
               	movl	$0x3, %edi
               	movl	$0xffffffff, %esi       # imm = 0xFFFFFFFF
               	leaq	<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	0x8(%rsp), %rdi
               	cmpq	%rdi, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0xb, %eax
               	addq	$0x28, %rsp
               	retq
