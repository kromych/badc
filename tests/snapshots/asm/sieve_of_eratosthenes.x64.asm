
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
               	cmpq	$0x186a0, %rax          # imm = 0x186A0
               	jge	<addr>
               	cmpb	$0x0, (%rdx,%rcx)
               	jne	<addr>
               	cmpl	$0x186a0, %eax          # imm = 0x186A0
               	jge	<addr>
               	movb	$0x1, %cs:(%rdx,%rax)
               	addq	%rcx, %rax
               	cmpl	$0x186a0, %eax          # imm = 0x186A0
               	jl	<addr>
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x2(%rax), %rdx
               	movl	$0x18682, %eax          # imm = 0x18682
               	xorl	%ecx, %ecx
               	vpxor	%xmm2, %xmm2, %xmm2
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rdx,%rcx), %rsi
               	vmovups	(%rsi), %ymm3
               	vpcmpeqb	%ymm2, %ymm3, %ymm3
               	vpand	<rip>, %ymm3, %ymm3
               	vpsadbw	%ymm1, %ymm3, %ymm3
               	vpaddq	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	$0x18680, %rcx          # imm = 0x18680
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	leaq	<rip>, %rdi # <addr>
               	vmovq	%xmm0, %rcx
               	vzeroupper
               	leaq	0x1(%rcx), %rdx
               	cmpb	$0x0, (%rdi,%rax)
               	cmoveq	%rdx, %rcx
               	incq	%rax
               	cmpl	$0x186a0, %eax          # imm = 0x186A0
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	$0x1, %edx
               	cmpl	$0x2578, %ecx           # imm = 0x2578
               	cmovneq	%rdx, %rax
               	retq
