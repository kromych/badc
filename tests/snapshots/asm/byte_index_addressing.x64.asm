
byte_index_addressing.x64:	file format elf64-x86-64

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

<get_s>:
               	movslq	%esi, %rsi
               	movsbq	(%rdi,%rsi), %rax
               	retq

<get_u>:
               	movslq	%esi, %rsi
               	movzbq	(%rdi,%rsi), %rax
               	retq

<get_long>:
               	movsbq	(%rdi,%rsi), %rax
               	retq

<get_unsigned>:
               	movl	%esi, %eax
               	movzbq	(%rdi,%rax), %rax
               	retq

<get_reversed>:
               	movslq	%esi, %rsi
               	movzbq	(%rdi,%rsi), %rax
               	retq

<put>:
               	movslq	%esi, %rsi
               	movb	$-0x4d, (%rdi,%rsi)
               	retq

<twice_s>:
               	movslq	%esi, %rsi
               	movsbq	(%rdi,%rsi), %rax
               	imull	$0x3e8, %eax, %ecx      # imm = 0x3E8
               	addl	%ecx, %eax
               	retq

<stored_s>:
               	movslq	%esi, %rsi
               	movb	%dl, (%rdi,%rsi)
               	movsbq	%dl, %rax
               	retq

<stored_u>:
               	movslq	%esi, %rsi
               	movl	$0x2c, %eax
               	movb	%al, (%rdi,%rsi)
               	retq

<across_pointer>:
               	movslq	%esi, %rsi
               	movsbq	(%rdi,%rsi), %rax
               	movb	$0x7, (%rdx)
               	imull	$0x64, %eax, %eax
               	movsbq	(%rdi,%rsi), %rcx
               	addl	%ecx, %eax
               	retq

<across_index>:
               	movslq	%esi, %rsi
               	movslq	%ecx, %rcx
               	movzbq	(%rdi,%rsi), %rax
               	movb	$0x9, (%rdx,%rcx)
               	imull	$0x64, %eax, %eax
               	movzbq	(%rdi,%rsi), %rcx
               	addl	%ecx, %eax
               	retq

<across_equal_index>:
               	movslq	%esi, %rsi
               	movslq	%edx, %rdx
               	movzbq	(%rdi,%rsi), %rax
               	movb	$0xb, (%rdi,%rdx)
               	imull	$0x64, %eax, %eax
               	movzbq	(%rdi,%rsi), %rcx
               	addl	%ecx, %eax
               	retq

<bump>:
               	movslq	%esi, %rsi
               	movzbq	(%rdi,%rsi), %rax
               	incl	%eax
               	movb	%al, (%rdi,%rsi)
               	retq

<across_call>:
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movslq	%esi, %r12
               	movzbq	(%rbx,%r12), %r13
               	movq	%rbx, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	imull	$0x64, %r13d, %eax
               	movzbq	(%rbx,%r12), %rcx
               	addl	%ecx, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	retq

<across_copy>:
               	movslq	%edx, %rdx
               	movzbq	(%rdi,%rdx), %rax
               	movq	(%rsi), %r10
               	movq	%r10, (%rdi)
               	imull	$0x64, %eax, %eax
               	movzbq	(%rdi,%rdx), %rcx
               	addl	%ecx, %eax
               	retq

<across_volatile>:
               	movslq	%esi, %rsi
               	movzbq	(%rdi,%rsi), %rax
               	movb	$0x3, (%rdx)
               	imull	$0x64, %eax, %eax
               	movzbq	(%rdi,%rsi), %rcx
               	addl	%ecx, %eax
               	retq

<across_word>:
               	movslq	%esi, %rsi
               	movzbq	(%rdi,%rsi), %rax
               	movl	$0x5050505, (%rdx)      # imm = 0x5050505
               	imull	$0x64, %eax, %eax
               	movzbq	(%rdi,%rsi), %rcx
               	addl	%ecx, %eax
               	retq

<count_zero>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	cmpq	$0x40, %rsi
               	jl	<addr>
               	movq	%rsi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpxor	%xmm2, %xmm2, %xmm2
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastb	%xmm3, %ymm3
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rdi,%rcx), %rdx
               	vmovups	(%rdx), %ymm4
               	vpcmpeqb	%ymm2, %ymm4, %ymm4
               	vpand	%ymm3, %ymm4, %ymm4
               	vpsadbw	%ymm1, %ymm4, %ymm4
               	vpaddq	%ymm4, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	0x1(%rcx), %rdx
               	cmpb	$0x0, (%rdi,%rax)
               	cmoveq	%rdx, %rcx
               	incq	%rax
               	vzeroupper
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>

<mark>:
               	movslq	%esi, %rsi
               	movq	%rsi, %rax
               	imulq	%rsi, %rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movb	$0x1, (%rdi,%rax)
               	addq	%rsi, %rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<main>:
               	subq	$0x38, %rsp
               	movb	$-0x80, <rip> # <addr>
               	movb	$0x78, <rip> # <addr>
               	movb	$-0x6f, <rip> # <addr>
               	movb	$-0x77, <rip> # <addr>
               	movb	$-0x5e, <rip> # <addr>
               	movb	$-0x66, <rip> # <addr>
               	movb	$-0x4d, <rip> # <addr>
               	movb	$-0x55, <rip> # <addr>
               	movb	$-0x3c, <rip> # <addr>
               	movb	$-0x44, <rip> # <addr>
               	movb	$-0x2b, <rip> # <addr>
               	movb	$-0x33, <rip> # <addr>
               	movb	$-0x1a, <rip> # <addr>
               	movb	$-0x22, <rip> # <addr>
               	movb	$-0x9, <rip> # <addr>
               	movb	$-0x11, <rip> # <addr>
               	movb	$0x8, <rip> # <addr>
               	movb	$0x0, <rip> # <addr>
               	movb	$0x19, <rip> # <addr>
               	movb	$0x11, <rip> # <addr>
               	movb	$0x2a, <rip> # <addr>
               	movb	$0x22, <rip> # <addr>
               	movb	$0x3b, <rip> # <addr>
               	movb	$0x33, <rip> # <addr>
               	movb	$0x4c, <rip> # <addr>
               	movb	$0x44, <rip> # <addr>
               	movb	$0x5d, <rip> # <addr>
               	movb	$0x55, <rip> # <addr>
               	movb	$0x6e, <rip> # <addr>
               	movb	$0x66, <rip> # <addr>
               	movb	$0x7f, <rip> # <addr>
               	movb	$0x77, <rip> # <addr>
               	movb	$-0x1, <rip> # <addr>
               	movl	<rip>, %esi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$-0x80, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x8(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$-0x1, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	leal	0xf(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x7f, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	<rip>, %esi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x78, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x8(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x7(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0xef, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x8(%rax), %esi
               	callq	<addr>
               	cmpl	$-0x80, %eax
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rdi
               	movl	<rip>, %esi # <addr>
               	callq	<addr>
               	cmpl	$-0x1, %eax
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	0x7(%rax), %esi
               	callq	<addr>
               	cmpl	$0x7f, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x1(%rax), %esi
               	callq	<addr>
               	cmpl	$0xef, %eax
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x10(%rax), %esi
               	callq	<addr>
               	cmpl	$0x78, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rdi
               	movslq	<rip>, %rax # <addr>
               	leaq	-0x8(%rax), %rsi
               	callq	<addr>
               	cmpl	$-0x80, %eax
               	jne	<addr>
               	movslq	<rip>, %rax # <addr>
               	leaq	0xf(%rax), %rsi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x7f, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	leal	0x7(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0xef, %eax
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x1(%rax), %esi
               	callq	<addr>
               	cmpl	$0xef, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x3(%rax), %esi
               	movq	$-0x4d, %rdx
               	callq	<addr>
               	movsbq	<rip>, %rax # <addr>
               	cmpl	$-0x4d, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x5(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$-0x4d, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	leal	0x5(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0xfffed2eb, %eax       # imm = 0xFFFED2EB
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	leal	0x2(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xc8, %edx
               	callq	<addr>
               	cmpl	$-0x38, %eax
               	jne	<addr>
               	movsbq	<rip>, %rax # <addr>
               	cmpl	$-0x38, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	leal	0x2(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x12c, %edx            # imm = 0x12C
               	callq	<addr>
               	cmpl	$0x2c, %eax
               	jne	<addr>
               	movzbq	<rip>, %rax # <addr>
               	cmpl	$0x2c, %eax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x6(%rax), %esi
               	movq	$-0x81, %rdx
               	callq	<addr>
               	cmpl	$0x7f, %eax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movsbq	<rip>, %rax # <addr>
               	cmpl	$0x7f, %eax
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x4(%rdi), %rdx
               	movb	$0x32, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x4(%rax), %esi
               	callq	<addr>
               	cmpl	$0x138f, %eax           # imm = 0x138F
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x4(%rax), %rdx
               	movb	$0x32, <rip> # <addr>
               	leaq	0x8(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x4(%rax), %esi
               	callq	<addr>
               	cmpl	$0x138f, %eax           # imm = 0x138F
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x3c, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x6(%rax), %esi
               	leaq	0x9(%rdi), %rdx
               	movl	<rip>, %eax # <addr>
               	leal	-0x3(%rax), %ecx
               	callq	<addr>
               	cmpl	$0x1779, %eax           # imm = 0x1779
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x38, %rsp
               	retq
               	movb	$0x3c, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x6(%rax), %esi
               	movl	<rip>, %eax # <addr>
               	leal	0x5(%rax), %ecx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	cmpl	$0x17ac, %eax           # imm = 0x17AC
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x38, %rsp
               	retq
               	movb	$0x3c, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x6(%rax), %esi
               	movl	<rip>, %eax # <addr>
               	leal	0x6(%rax), %edx
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x177b, %eax           # imm = 0x177B
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x38, %rsp
               	retq
               	movb	$0x3c, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x6(%rax), %esi
               	movl	<rip>, %eax # <addr>
               	leal	0x7(%rax), %edx
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x17ac, %eax           # imm = 0x17AC
               	je	<addr>
               	movl	$0x11, %eax
               	addq	$0x38, %rsp
               	retq
               	movb	$-0x1, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x6(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x639c, %eax           # imm = 0x639C
               	je	<addr>
               	movl	$0x12, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdi)
               	leaq	0x20(%rsp), %rsi
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rsi)
               	movl	<rip>, %eax # <addr>
               	leal	0x3(%rax), %edx
               	callq	<addr>
               	cmpl	$0x19e, %eax            # imm = 0x19E
               	je	<addr>
               	movl	$0x13, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	0x6(%rdi), %rdx
               	movb	$0x3c, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x6(%rax), %esi
               	callq	<addr>
               	cmpl	$0x1773, %eax           # imm = 0x1773
               	je	<addr>
               	movl	$0x14, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x3c00, 0x28(%rsp)     # imm = 0x3C00
               	movl	<rip>, %eax # <addr>
               	leal	0x1(%rax), %esi
               	leaq	0x28(%rsp), %rdi
               	leaq	0x28(%rsp), %rdx
               	callq	<addr>
               	cmpl	$0x1775, %eax           # imm = 0x1775
               	je	<addr>
               	movl	$0x15, %eax
               	addq	$0x38, %rsp
               	retq
               	movw	$0x101, <rip> # imm = 0x101
                                                # <addr>
               	movl	$0x2, %ecx
               	jmp	<addr>
               	incq	%rcx
               	movl	%ecx, %eax
               	imull	%ecx, %eax
               	nopl	(%rax)
               	cmpl	$0x40, %eax
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	cmpb	$0x0, (%rdi,%rcx)
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x40(%rax), %edx
               	movq	%rcx, 0x8(%rsp)
               	movq	%rcx, %rsi
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x40(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpq	$0x12, %rax
               	jne	<addr>
               	movl	<rip>, %esi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x16, %eax
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x38, %rsp
               	retq
