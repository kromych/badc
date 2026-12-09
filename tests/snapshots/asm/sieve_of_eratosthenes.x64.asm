
sieve_of_eratosthenes.x64:	file format elf64-x86-64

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

<main>:
               	movl	$0x2, %ecx
               	leaq	<rip>, %rdx # <addr>
               	jmp	<addr>
               	incq	%rcx
               	movq	%rcx, %rax
               	imulq	%rcx, %rax
               	nopl	(%rax,%rax)
               	cmpq	$0x186a0, %rax          # imm = 0x186A0
               	jge	<addr>
               	cmpb	$0x0, (%rdx,%rcx)
               	jne	<addr>
               	cmpl	$0x186a0, %eax          # imm = 0x186A0
               	jge	<addr>
               	movb	$0x1, (%rdx,%rax)
               	addq	%rcx, %rax
               	nopl	(%rax)
               	cmpl	$0x186a0, %eax          # imm = 0x186A0
               	jl	<addr>
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x2, %eax
               	movl	$0x186a0, %edx          # imm = 0x186A0
               	cmpl	%edx, %eax
               	setl	%sil
               	movzbq	%sil, %rsi
               	subq	%rax, %rdx
               	cmpl	$0x40, %edx
               	setae	%r8b
               	movzbq	%r8b, %r8
               	leaq	<rip>, %rdi # <addr>
               	andq	%r8, %rsi
               	testq	%rsi, %rsi
               	je	<addr>
               	andq	$-0x20, %rdx
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%rax), %rsi
               	addq	%rdx, %rax
               	xorl	%ecx, %ecx
               	vpxor	%xmm2, %xmm2, %xmm2
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastb	%xmm3, %ymm3
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm4
               	vpcmpeqb	%ymm2, %ymm4, %ymm4
               	vpand	%ymm3, %ymm4, %ymm4
               	vpsadbw	%ymm1, %ymm4, %ymm4
               	vpaddq	%ymm4, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	cmpl	$0x186a0, %eax          # imm = 0x186A0
               	jge	<addr>
               	leaq	0x1(%rcx), %rdx
               	cmpb	$0x0, (%rdi,%rax)
               	cmoveq	%rdx, %rcx
               	incq	%rax
               	vzeroupper
               	cmpl	$0x186a0, %eax          # imm = 0x186A0
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	$0x1, %edx
               	cmpl	$0x2578, %ecx           # imm = 0x2578
               	cmovneq	%rdx, %rax
               	retq
