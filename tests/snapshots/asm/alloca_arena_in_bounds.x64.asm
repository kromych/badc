
alloca_arena_in_bounds.x64:	file format elf64-x86-64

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
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%rbx
               	movl	$0x1f40, %edx           # imm = 0x1F40
               	movq	%rdx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rbx
               	subq	%r11, %rbx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rbx, %rsp
               	movq	%rbx, %rdi
               	movl	$0x3, %esi
               	vzeroupper
               	callq	<addr>
               	movl	$0x1f40, %ecx           # imm = 0x1F40
               	xorl	%eax, %eax
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rbx,%rax), %rdx
               	vmovups	(%rdx), %ymm2
               	vpsadbw	%ymm1, %ymm2, %ymm2
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rax
               	nopl	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorl	%ecx, %ecx
               	movl	$0x1, %edx
               	cmpl	$0x5dc0, %eax           # imm = 0x5DC0
               	cmovneq	%rdx, %rcx
               	movq	%rcx, %rax
               	leaq	-0x20(%rbp), %rsp
               	popq	%rbx
               	vzeroupper
               	leave
               	retq
