
sse_sse2_ssse3_m64_forms_follow_the_sdm.x64:	file format elf64-x86-64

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

<sse_lanes>:
               	subq	$0x50, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ebp, %ebp
               	movabsq	$-0xffff00000001, %r15  # imm = 0xFFFF0000FFFFFFFF
               	movabsq	$0x2545f4914f6cdd1d, %rbx # imm = 0x2545F4914F6CDD1D
               	movq	<rip>, %rdx # <addr>
               	movq	%rdx, %rax
               	shrq	$0xc, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, %rax
               	shlq	$0x19, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x1b, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, %rcx
               	imulq	%rbx, %rcx
               	movq	%rdx, %rax
               	shrq	$0xc, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, %rax
               	shlq	$0x19, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x1b, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, <rip> # <addr>
               	imulq	%rbx, %rdx
               	xorl	%eax, %eax
               	movq	%rcx, %xmm0
               	jmp	<addr>
               	incq	%rax
               	movq	%xmm0, %rcx
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rdx, %rdi
               	testb	$0x3, %dil
               	jne	<addr>
               	movl	$0xff, %edi
               	shlxq	%rsi, %rdi, %rdi
               	andnq	%rcx, %rdi, %rdi
               	leaq	<rip>, %r8 # <addr>
               	leaq	0x2(%rsi), %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andq	$0x3, %rcx
               	movzbq	(%r8,%rcx), %rcx
               	shlxq	%rsi, %rcx, %rcx
               	orq	%rcx, %rdi
               	movq	%rdi, %xmm0
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shrq	$0xc, %rax
               	xorq	%rax, %rsi
               	movq	%rsi, %rax
               	shlq	$0x19, %rax
               	xorq	%rax, %rsi
               	movq	%rsi, %rax
               	shrq	$0x1b, %rax
               	xorq	%rax, %rsi
               	movq	%rsi, %rax
               	imulq	%rbx, %rax
               	movq	%rsi, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rsi
               	movq	%rsi, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rsi
               	movq	%rsi, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rsi
               	movq	%rsi, <rip> # <addr>
               	imulq	%rbx, %rsi
               	xorl	%edx, %edx
               	jmp	<addr>
               	incq	%rdx
               	cmpl	$0x8, %edx
               	jge	<addr>
               	movq	%rdx, %rdi
               	shlq	$0x3, %rdi
               	shrxq	%rdi, %rsi, %r8
               	testb	$0x3, %r8b
               	jne	<addr>
               	movl	$0xff, %r8d
               	shlxq	%rdi, %r8, %r8
               	andnq	%rax, %r8, %r8
               	leaq	<rip>, %r9 # <addr>
               	leaq	0x2(%rdi), %rax
               	shrxq	%rax, %rsi, %rax
               	andq	$0x3, %rax
               	movzbq	(%r9,%rax), %rax
               	shlxq	%rdi, %rax, %rax
               	orq	%r8, %rax
               	jmp	<addr>
               	movq	%rcx, %rdx
               	andq	$0xff, %rdx
               	movq	%rax, %rsi
               	andq	$0xff, %rsi
               	addq	%rsi, %rdx
               	incq	%rdx
               	shrq	%rdx
               	movq	%rcx, %rsi
               	shrq	$0x8, %rsi
               	andq	$0xff, %rsi
               	movq	%rax, %rdi
               	shrq	$0x8, %rdi
               	andq	$0xff, %rdi
               	addq	%rdi, %rsi
               	incq	%rsi
               	shrq	%rsi
               	shlq	$0x8, %rsi
               	orq	%rsi, %rdx
               	movq	%rcx, %rsi
               	shrq	$0x10, %rsi
               	andq	$0xff, %rsi
               	movq	%rax, %rdi
               	shrq	$0x10, %rdi
               	andq	$0xff, %rdi
               	addq	%rdi, %rsi
               	incq	%rsi
               	shrq	%rsi
               	shlq	$0x10, %rsi
               	orq	%rsi, %rdx
               	movq	%rcx, %rsi
               	shrq	$0x18, %rsi
               	andq	$0xff, %rsi
               	movq	%rax, %rdi
               	shrq	$0x18, %rdi
               	andq	$0xff, %rdi
               	addq	%rdi, %rsi
               	incq	%rsi
               	shrq	%rsi
               	shlq	$0x18, %rsi
               	orq	%rsi, %rdx
               	movq	%rcx, %rsi
               	shrq	$0x20, %rsi
               	andq	$0xff, %rsi
               	movq	%rax, %rdi
               	shrq	$0x20, %rdi
               	andq	$0xff, %rdi
               	addq	%rdi, %rsi
               	incq	%rsi
               	shrq	%rsi
               	shlq	$0x20, %rsi
               	orq	%rsi, %rdx
               	movq	%rcx, %rsi
               	shrq	$0x28, %rsi
               	andq	$0xff, %rsi
               	movq	%rax, %rdi
               	shrq	$0x28, %rdi
               	andq	$0xff, %rdi
               	addq	%rdi, %rsi
               	incq	%rsi
               	shrq	%rsi
               	shlq	$0x28, %rsi
               	orq	%rsi, %rdx
               	movq	%rcx, %rsi
               	shrq	$0x30, %rsi
               	andq	$0xff, %rsi
               	movq	%rax, %rdi
               	shrq	$0x30, %rdi
               	andq	$0xff, %rdi
               	addq	%rdi, %rsi
               	incq	%rsi
               	shrq	%rsi
               	shlq	$0x30, %rsi
               	orq	%rsi, %rdx
               	movq	%rcx, %rsi
               	shrq	$0x38, %rsi
               	movq	%rax, %rdi
               	shrq	$0x38, %rdi
               	addq	%rdi, %rsi
               	incq	%rsi
               	shrq	%rsi
               	shlq	$0x38, %rsi
               	orq	%rsi, %rdx
               	movq	%rax, %xmm3
               	vpavgb	%xmm3, %xmm0, %xmm3
               	vmovq	%xmm3, %rsi
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	movq	%rax, %xmm3
               	vpavgb	%xmm3, %xmm0, %xmm4
               	vmovq	%xmm4, %rsi
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	movq	%rcx, %rdx
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	movq	%rax, %rsi
               	andq	$0xffff, %rsi           # imm = 0xFFFF
               	addq	%rsi, %rdx
               	incq	%rdx
               	shrq	%rdx
               	movq	%rcx, %rsi
               	shrq	$0x10, %rsi
               	andq	$0xffff, %rsi           # imm = 0xFFFF
               	movq	%rax, %rdi
               	shrq	$0x10, %rdi
               	andq	$0xffff, %rdi           # imm = 0xFFFF
               	addq	%rdi, %rsi
               	incq	%rsi
               	shrq	%rsi
               	shlq	$0x10, %rsi
               	orq	%rsi, %rdx
               	movq	%rcx, %rsi
               	shrq	$0x20, %rsi
               	andq	$0xffff, %rsi           # imm = 0xFFFF
               	movq	%rax, %rdi
               	shrq	$0x20, %rdi
               	andq	$0xffff, %rdi           # imm = 0xFFFF
               	addq	%rdi, %rsi
               	incq	%rsi
               	shrq	%rsi
               	shlq	$0x20, %rsi
               	orq	%rsi, %rdx
               	movq	%rcx, %rsi
               	shrq	$0x30, %rsi
               	movq	%rax, %rdi
               	shrq	$0x30, %rdi
               	addq	%rdi, %rsi
               	incq	%rsi
               	shrq	%rsi
               	shlq	$0x30, %rsi
               	orq	%rsi, %rdx
               	vpavgw	%xmm3, %xmm0, %xmm4
               	vmovq	%xmm4, %rsi
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	vpavgw	%xmm3, %xmm0, %xmm3
               	vmovq	%xmm3, %rsi
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	xorl	%edx, %edx
               	movq	%rdx, %r8
               	movq	%rdx, %r9
               	movq	%rdx, %rdi
               	shlq	$0x4, %rdi
               	shrxq	%rdi, %rcx, %rsi
               	andq	$0xffff, %rsi           # imm = 0xFFFF
               	movq	%rsi, %r10
               	shrq	$0xf, %r10
               	leaq	-0x10000(%rsi), %r11
               	testq	%r10, %r10
               	cmovneq	%r11, %rsi
               	shrxq	%rdi, %rax, %rdi
               	andq	$0xffff, %rdi           # imm = 0xFFFF
               	movq	%rdi, %r10
               	shrq	$0xf, %r10
               	leaq	-0x10000(%rdi), %r11
               	testq	%r10, %r10
               	cmovneq	%r11, %rdi
               	cmpl	%edi, %esi
               	movq	%rdi, %r10
               	cmovgq	%rsi, %r10
               	movq	%r10, %r11
               	andq	$0xffff, %r11           # imm = 0xFFFF
               	movq	%rdx, %r10
               	shlq	$0x4, %r10
               	shlxq	%r10, %r11, %r11
               	orq	%r11, %r9
               	cmpl	%edi, %esi
               	cmovgeq	%rdi, %rsi
               	andq	$0xffff, %rsi           # imm = 0xFFFF
               	shlxq	%r10, %rsi, %rsi
               	orq	%rsi, %r8
               	incq	%rdx
               	cmpl	$0x4, %edx
               	jl	<addr>
               	movq	%rax, %xmm3
               	vpmaxsw	%xmm3, %xmm0, %xmm4
               	vmovq	%xmm4, %rdx
               	cmpq	%r9, %rdx
               	jne	<addr>
               	vpmaxsw	%xmm3, %xmm0, %xmm4
               	vmovq	%xmm4, %rdx
               	nop
               	cmpq	%r9, %rdx
               	jne	<addr>
               	vpminsw	%xmm3, %xmm0, %xmm4
               	vmovq	%xmm4, %rdx
               	cmpq	%r8, %rdx
               	jne	<addr>
               	vpminsw	%xmm3, %xmm0, %xmm3
               	vmovq	%xmm3, %rdx
               	cmpq	%r8, %rdx
               	jne	<addr>
               	xorl	%edx, %edx
               	movq	%rdx, %r9
               	movq	%rdx, %r10
               	movq	%rdx, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %rsi
               	andq	$0xff, %rsi
               	shrxq	%r8, %rax, %rdi
               	andq	$0xff, %rdi
               	cmpl	%edi, %esi
               	movq	%rdi, %r11
               	cmovaq	%rsi, %r11
               	shlxq	%r8, %r11, %r11
               	orq	%r11, %r10
               	cmpl	%edi, %esi
               	cmovaeq	%rdi, %rsi
               	shlxq	%r8, %rsi, %rsi
               	orq	%rsi, %r9
               	incq	%rdx
               	cmpl	$0x8, %edx
               	jl	<addr>
               	movq	%rax, %xmm3
               	vpmaxub	%xmm3, %xmm0, %xmm4
               	vmovq	%xmm4, %rdx
               	cmpq	%r10, %rdx
               	jne	<addr>
               	vpmaxub	%xmm3, %xmm0, %xmm4
               	vmovq	%xmm4, %rdx
               	nopl	(%rax,%rax)
               	cmpq	%r10, %rdx
               	jne	<addr>
               	vpminub	%xmm3, %xmm0, %xmm4
               	vmovq	%xmm4, %rdx
               	cmpq	%r9, %rdx
               	jne	<addr>
               	vpminub	%xmm3, %xmm0, %xmm3
               	vmovq	%xmm3, %rdx
               	cmpq	%r9, %rdx
               	jne	<addr>
               	xorl	%edx, %edx
               	vpinsrd	$0x0, %edx, %xmm2, %xmm2
               	jmp	<addr>
               	vmovd	%xmm2, %esi
               	movslq	%esi, %rsi
               	shll	$0x3, %esi
               	movslq	%esi, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	andq	$0xff, %rsi
               	shrq	$0x7, %rsi
               	vmovd	%xmm2, %edi
               	movslq	%edi, %rdi
               	shlxq	%rdi, %rsi, %rsi
               	orl	%esi, %edx
               	vmovd	%xmm2, %esi
               	movslq	%esi, %rsi
               	incl	%esi
               	vpinsrd	$0x0, %esi, %xmm2, %xmm2
               	vmovd	%xmm2, %esi
               	movslq	%esi, %rsi
               	cmpq	$0x8, %rsi
               	jl	<addr>
               	xorl	%esi, %esi
               	vmovq	%rcx, %xmm3
               	pmovmskb	%xmm3, %edi
               	cmpl	%edx, %edi
               	jne	<addr>
               	vmovq	%rcx, %xmm3
               	pmovmskb	%xmm3, %edi
               	nopw	(%rax,%rax)
               	cmpl	%edx, %edi
               	jne	<addr>
               	movq	%rcx, %rdx
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	movq	%rax, %rdi
               	andq	$0xffff, %rdi           # imm = 0xFFFF
               	imulq	%rdi, %rdx
               	shrq	$0x10, %rdx
               	movq	%rcx, %rdi
               	shrq	$0x10, %rdi
               	andq	$0xffff, %rdi           # imm = 0xFFFF
               	movq	%rax, %r8
               	shrq	$0x10, %r8
               	andq	$0xffff, %r8            # imm = 0xFFFF
               	imulq	%r8, %rdi
               	shrq	$0x10, %rdi
               	shlq	$0x10, %rdi
               	orq	%rdi, %rdx
               	movq	%rcx, %rdi
               	shrq	$0x20, %rdi
               	andq	$0xffff, %rdi           # imm = 0xFFFF
               	movq	%rax, %r8
               	shrq	$0x20, %r8
               	andq	$0xffff, %r8            # imm = 0xFFFF
               	imulq	%r8, %rdi
               	shrq	$0x10, %rdi
               	shlq	$0x20, %rdi
               	orq	%rdi, %rdx
               	movq	%rcx, %rdi
               	shrq	$0x30, %rdi
               	movq	%rax, %r8
               	shrq	$0x30, %r8
               	imulq	%r8, %rdi
               	shrq	$0x10, %rdi
               	shlq	$0x30, %rdi
               	orq	%rdi, %rdx
               	movq	%rax, %xmm3
               	vpmulhuw	%xmm3, %xmm0, %xmm4
               	vmovq	%xmm4, %rdi
               	cmpq	%rdx, %rdi
               	jne	<addr>
               	vpmulhuw	%xmm3, %xmm0, %xmm3
               	vmovq	%xmm3, %rdi
               	nopw	(%rax,%rax)
               	cmpq	%rdx, %rdi
               	jne	<addr>
               	vpinsrd	$0x0, %esi, %xmm1, %xmm1
               	jmp	<addr>
               	vmovd	%xmm1, %edx
               	movslq	%edx, %rdx
               	shll	$0x3, %edx
               	movslq	%edx, %rdx
               	shrxq	%rdx, %rcx, %rdx
               	andq	$0xff, %rdx
               	vmovd	%xmm1, %edi
               	movslq	%edi, %rdi
               	shll	$0x3, %edi
               	movslq	%edi, %rdi
               	shrxq	%rdi, %rax, %rdi
               	andq	$0xff, %rdi
               	subq	%rdi, %rdx
               	movq	%rdx, %rdi
               	negq	%rdi
               	testl	%edx, %edx
               	cmovlq	%rdi, %rdx
               	addq	%rdx, %rsi
               	vmovd	%xmm1, %edx
               	movslq	%edx, %rdx
               	incl	%edx
               	vpinsrd	$0x0, %edx, %xmm1, %xmm1
               	vmovd	%xmm1, %edx
               	movslq	%edx, %rdx
               	cmpq	$0x8, %rdx
               	jl	<addr>
               	movq	%rax, %xmm3
               	vpsadbw	%xmm3, %xmm0, %xmm4
               	vmovq	%xmm4, %rdx
               	nop
               	cmpq	%rsi, %rdx
               	jne	<addr>
               	vpsadbw	%xmm3, %xmm0, %xmm3
               	vmovq	%xmm3, %rdx
               	cmpq	%rsi, %rdx
               	jne	<addr>
               	vmovq	%rcx, %xmm3
               	pshuflw	$0x0, %xmm3, %xmm3      # xmm3 = xmm3[0,0,0,0,4,5,6,7]
               	vmovq	%xmm3, %r8
               	movq	%rcx, %rsi
               	andq	$0xffff, %rsi           # imm = 0xFFFF
               	movq	%rsi, %rdx
               	shlq	$0x10, %rdx
               	orq	%rsi, %rdx
               	shlq	$0x20, %rsi
               	orq	%rsi, %rdx
               	movq	%rcx, %r9
               	shlq	$0x30, %r9
               	orq	%r9, %rdx
               	cmpq	%rdx, %r8
               	jne	<addr>
               	vmovq	%rcx, %xmm3
               	pshuflw	$0x0, %xmm3, %xmm3      # xmm3 = xmm3[0,0,0,0,4,5,6,7]
               	vmovq	%xmm3, %r8
               	cmpq	%rdx, %r8
               	jne	<addr>
               	vmovq	%rcx, %xmm3
               	pshuflw	$0x1b, %xmm3, %xmm3     # xmm3 = xmm3[3,2,1,0,4,5,6,7]
               	vmovq	%xmm3, %r10
               	movq	%rcx, %rdx
               	shrq	$0x30, %rdx
               	movq	%rcx, %r14
               	shrq	$0x20, %r14
               	movq	%r14, %rdi
               	andq	$0xffff, %rdi           # imm = 0xFFFF
               	movq	%rdi, %r8
               	shlq	$0x10, %r8
               	orq	%r8, %rdx
               	movq	%rcx, %r8
               	shrq	$0x10, %r8
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	movq	%r8, %r11
               	shlq	$0x20, %r11
               	orq	%r11, %rdx
               	orq	%r9, %rdx
               	cmpq	%rdx, %r10
               	jne	<addr>
               	vmovq	%rcx, %xmm3
               	pshuflw	$0x1b, %xmm3, %xmm3     # xmm3 = xmm3[3,2,1,0,4,5,6,7]
               	vmovq	%xmm3, %r9
               	movq	%rcx, %r10
               	shrq	$0x10, %r10
               	shlq	$0x20, %r8
               	cmpq	%rdx, %r9
               	jne	<addr>
               	vmovq	%rcx, %xmm3
               	pshuflw	$0x4e, %xmm3, %xmm3     # xmm3 = xmm3[2,3,0,1,4,5,6,7]
               	vmovq	%xmm3, %r11
               	movq	%rcx, %r9
               	shrq	$0x30, %r9
               	movq	%r9, %rdx
               	shlq	$0x10, %rdx
               	orq	%rdi, %rdx
               	orq	%rsi, %rdx
               	shlq	$0x30, %r10
               	orq	%r10, %rdx
               	cmpq	%rdx, %r11
               	jne	<addr>
               	vmovq	%rcx, %xmm3
               	pshuflw	$0x4e, %xmm3, %xmm3     # xmm3 = xmm3[2,3,0,1,4,5,6,7]
               	vmovq	%xmm3, %rsi
               	movq	%rcx, %r11
               	shrq	$0x10, %r11
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	vmovq	%rcx, %xmm3
               	pshuflw	$0x93, %xmm3, %xmm3     # xmm3 = xmm3[3,0,1,2,4,5,6,7]
               	vmovq	%xmm3, %rsi
               	movq	%rcx, %r10
               	andq	$0xffff, %r10           # imm = 0xFFFF
               	movq	%r10, %rdx
               	shlq	$0x10, %rdx
               	orq	%r9, %rdx
               	andq	$0xffff, %r11           # imm = 0xFFFF
               	orq	%r8, %rdx
               	shlq	$0x30, %r14
               	orq	%r14, %rdx
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	vmovq	%rcx, %xmm3
               	pshuflw	$0x93, %xmm3, %xmm3     # xmm3 = xmm3[3,0,1,2,4,5,6,7]
               	vmovq	%xmm3, %rsi
               	movq	%rcx, %r14
               	shrq	$0x20, %r14
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	vmovq	%rcx, %xmm3
               	pshuflw	$0xe4, %xmm3, %xmm3     # xmm3 = xmm3[0,1,2,3,4,5,6,7]
               	vmovq	%xmm3, %rsi
               	movq	%r11, %rdx
               	shlq	$0x10, %rdx
               	orq	%r10, %rdx
               	movq	%rdi, %r8
               	shlq	$0x20, %r8
               	orq	%r8, %rdx
               	shlq	$0x30, %r9
               	orq	%r9, %rdx
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	vmovq	%rcx, %xmm3
               	pshuflw	$0xe4, %xmm3, %xmm3     # xmm3 = xmm3[0,1,2,3,4,5,6,7]
               	vmovq	%xmm3, %r8
               	movq	%rcx, %rsi
               	shrq	$0x30, %rsi
               	movq	%rsi, %r9
               	shlq	$0x30, %r9
               	cmpq	%rdx, %r8
               	jne	<addr>
               	vmovq	%rcx, %xmm3
               	pshuflw	$0xff, %xmm3, %xmm3     # xmm3 = xmm3[3,3,3,3,4,5,6,7]
               	vmovq	%xmm3, %r8
               	movq	%rcx, %rdx
               	shrq	$0x30, %rdx
               	movq	%rdx, %r13
               	shlq	$0x10, %r13
               	orq	%r13, %rsi
               	shlq	$0x20, %rdx
               	orq	%rdx, %rsi
               	orq	%r9, %rsi
               	cmpq	%rsi, %r8
               	jne	<addr>
               	xorl	%edx, %edx
               	vmovq	%rcx, %xmm3
               	pshuflw	$0xff, %xmm3, %xmm3     # xmm3 = xmm3[3,3,3,3,4,5,6,7]
               	vmovq	%xmm3, %r8
               	movq	%rcx, %r9
               	shrq	$0x30, %r9
               	cmpq	%rsi, %r8
               	jne	<addr>
               	movswq	%cx, %rsi
               	andl	$0xffff, %esi           # imm = 0xFFFF
               	cmpl	%r10d, %esi
               	jne	<addr>
               	movswq	%ax, %rsi
               	movapd	%xmm0, %xmm3
               	vpinsrw	$0x0, %esi, %xmm3, %xmm3
               	vmovq	%xmm3, %r10
               	movq	%rcx, %r8
               	andq	$-0x10000, %r8          # imm = 0xFFFF0000
               	movq	%rax, %r13
               	andq	$0xffff, %r13           # imm = 0xFFFF
               	orq	%r13, %r8
               	cmpq	%r8, %r10
               	jne	<addr>
               	movapd	%xmm0, %xmm3
               	vpinsrw	$0x0, %esi, %xmm3, %xmm3
               	vmovq	%xmm3, %r8
               	movapd	%xmm0, %xmm3
               	vpinsrw	$0x0, %esi, %xmm3, %xmm3
               	vmovq	%xmm3, %r10
               	cmpq	%r10, %r8
               	jne	<addr>
               	movq	%rcx, %r8
               	shrq	$0x10, %r8
               	movswq	%r8w, %r8
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	cmpl	%r11d, %r8d
               	jne	<addr>
               	movapd	%xmm0, %xmm3
               	vpinsrw	$0x1, %esi, %xmm3, %xmm3
               	vmovq	%xmm3, %r11
               	movabsq	$-0xffff0001, %r10      # imm = 0xFFFFFFFF0000FFFF
               	andq	%rcx, %r10
               	movq	%rax, %r8
               	andq	$0xffff, %r8            # imm = 0xFFFF
               	movq	%r8, %r13
               	shlq	$0x10, %r13
               	orq	%r13, %r10
               	cmpq	%r10, %r11
               	jne	<addr>
               	movapd	%xmm0, %xmm3
               	vpinsrw	$0x1, %esi, %xmm3, %xmm3
               	vmovq	%xmm3, %r10
               	movapd	%xmm0, %xmm3
               	vpinsrw	$0x1, %esi, %xmm3, %xmm3
               	vmovq	%xmm3, %r11
               	cmpq	%r11, %r10
               	jne	<addr>
               	movswq	%r14w, %r10
               	andl	$0xffff, %r10d          # imm = 0xFFFF
               	cmpl	%edi, %r10d
               	jne	<addr>
               	movapd	%xmm0, %xmm3
               	vpinsrw	$0x2, %esi, %xmm3, %xmm3
               	vmovq	%xmm3, %r10
               	movq	%rcx, %rdi
               	andq	%r15, %rdi
               	shlq	$0x20, %r8
               	orq	%r8, %rdi
               	cmpq	%rdi, %r10
               	jne	<addr>
               	movapd	%xmm0, %xmm3
               	vpinsrw	$0x2, %esi, %xmm3, %xmm3
               	vmovq	%xmm3, %rdi
               	movapd	%xmm0, %xmm3
               	vpinsrw	$0x2, %esi, %xmm3, %xmm3
               	vmovq	%xmm3, %r8
               	cmpq	%r8, %rdi
               	jne	<addr>
               	movswq	%r9w, %rdi
               	andl	$0xffff, %edi           # imm = 0xFFFF
               	cmpl	%r9d, %edi
               	jne	<addr>
               	movapd	%xmm0, %xmm3
               	vpinsrw	$0x3, %esi, %xmm3, %xmm3
               	vmovq	%xmm3, %r8
               	movabsq	$0xffffffffffff, %rdi   # imm = 0xFFFFFFFFFFFF
               	andq	%rcx, %rdi
               	movq	%rax, %r9
               	shlq	$0x30, %r9
               	orq	%r9, %rdi
               	cmpq	%rdi, %r8
               	jne	<addr>
               	movapd	%xmm0, %xmm3
               	vpinsrw	$0x3, %esi, %xmm3, %xmm3
               	vmovq	%xmm3, %rdi
               	movapd	%xmm0, %xmm3
               	vpinsrw	$0x3, %esi, %xmm3, %xmm3
               	vmovq	%xmm3, %rsi
               	cmpq	%rsi, %rdi
               	jne	<addr>
               	movb	$-0x5f, %cs:0x61(%rsp)
               	movw	$0xa1a0, 0x50(%rsp)     # imm = 0xA1A0
               	movw	$0xa3a2, 0x62(%rsp)     # imm = 0xA3A2
               	movw	$0xa3a2, 0x52(%rsp)     # imm = 0xA3A2
               	movw	$0xa5a4, 0x64(%rsp)     # imm = 0xA5A4
               	movw	$0xa5a4, 0x54(%rsp)     # imm = 0xA5A4
               	movw	$0xa7a6, 0x66(%rsp)     # imm = 0xA7A6
               	movw	$0xa7a6, 0x56(%rsp)     # imm = 0xA7A6
               	movb	$-0x58, 0x68(%rsp)
               	movw	$0xa9a8, 0x58(%rsp)     # imm = 0xA9A8
               	jmp	<addr>
               	incq	%rdx
               	cmpl	$0x8, %edx
               	jge	<addr>
               	movq	%rdx, %rdi
               	shlq	$0x3, %rdi
               	shrxq	%rdi, %rax, %rsi
               	testb	$-0x80, %sil
               	je	<addr>
               	shrxq	%rdi, %rcx, %rsi
               	movb	%sil, 0x61(%rsp,%rdx)
               	jmp	<addr>
               	movsd	%xmm0, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jge	<addr>
               	nop
               	testb	$-0x80, 0x38(%rsp,%rcx)
               	je	<addr>
               	movsbq	0x30(%rsp,%rcx), %rdx
               	movb	%dl, 0x51(%rsp,%rcx)
               	jmp	<addr>
               	cmpb	$-0x60, 0x50(%rsp)
               	jne	<addr>
               	movzbq	0x51(%rsp), %rcx
               	movzbq	0x61(%rsp), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	movzbq	%cs:0x52(%rsp), %rcx
               	movzbq	0x62(%rsp), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	movzbq	0x53(%rsp), %rcx
               	movzbq	0x63(%rsp), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	movzbq	0x54(%rsp), %rcx
               	movzbq	0x64(%rsp), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	movzbq	%cs:0x55(%rsp), %rcx
               	movzbq	%cs:0x65(%rsp), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	movzbq	0x56(%rsp), %rcx
               	movzbq	0x66(%rsp), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	movzbq	0x57(%rsp), %rcx
               	movzbq	0x67(%rsp), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	movzbq	%cs:0x58(%rsp), %rcx
               	movzbq	%cs:0x68(%rsp), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	cmpb	$-0x57, 0x59(%rsp)
               	jne	<addr>
               	movq	%rax, 0x40(%rsp)
               	movsd	%xmm0, 0x48(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	testb	$-0x80, 0x48(%rsp,%rax)
               	je	<addr>
               	movsbq	0x40(%rsp,%rax), %rcx
               	movb	%cl, 0x51(%rsp,%rax)
               	jmp	<addr>
               	incl	%ebp
               	cmpl	$0x7d0, %ebp            # imm = 0x7D0
               	jl	<addr>
               	leaq	0x68(%rsp), %rax
               	movabsq	$0x123456789abcdef, %rcx # imm = 0x123456789ABCDEF
               	movntiq	%rcx, (%rax)
               	sfence
               	movq	0x68(%rsp), %rax
               	movabsq	$0x123456789abcdef, %r11 # imm = 0x123456789ABCDEF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x98, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x92, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x89, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x89, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x88, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x88, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x87, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x87, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x86, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x86, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x7f, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x7e, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x7d, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x7c, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x7b, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x7a, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x77, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x71, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x6d, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x69, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x68, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x61, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x60, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x59, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0x55, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq

<sse_conversions>:
               	subq	$0xe8, %rsp
               	movl	$0x40200000, 0x30(%rsp) # imm = 0x40200000
               	movl	$0xc0600000, 0x34(%rsp) # imm = 0xC0600000
               	movl	$0x501502f9, 0x38(%rsp) # imm = 0x501502F9
               	movl	$0x7fc00000, 0x3c(%rsp) # imm = 0x7FC00000
               	movss	0x30(%rsp), %xmm0
               	movss	0x34(%rsp), %xmm1
               	vinsertps	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0],xmm0[2,3]
               	movss	0x38(%rsp), %xmm1
               	vinsertps	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[0],xmm0[3]
               	movss	0x3c(%rsp), %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[0]
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x3, %eax, %xmm1, %xmm1
               	cvtps2dq	%xmm1, %xmm1
               	vmovq	%xmm1, %rax
               	movabsq	$-0x3fffffffe, %r11     # imm = 0xFFFFFFFC00000002
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xb0, %eax
               	addq	$0xe8, %rsp
               	retq
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	cvtps2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x3fffffffe, %r11     # imm = 0xFFFFFFFC00000002
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xb1, %eax
               	addq	$0xe8, %rsp
               	retq
               	movl	$0x501502f9, 0x40(%rsp) # imm = 0x501502F9
               	movl	$0x7fc00000, 0x44(%rsp) # imm = 0x7FC00000
               	movl	$0x0, 0x48(%rsp)
               	movl	$0x0, 0x4c(%rsp)
               	movss	0x40(%rsp), %xmm0
               	movss	0x44(%rsp), %xmm1
               	vinsertps	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0],xmm0[2,3]
               	movss	0x48(%rsp), %xmm1
               	vinsertps	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[0],xmm0[3]
               	movss	0x4c(%rsp), %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[0]
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	cvtps2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x7fffffff80000000, %r11 # imm = 0x8000000080000000
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xb2, %eax
               	addq	$0xe8, %rsp
               	retq
               	movl	$0xc02ccccd, 0x50(%rsp) # imm = 0xC02CCCCD
               	movl	$0x402ccccd, 0x54(%rsp) # imm = 0x402CCCCD
               	movl	$0x0, 0x58(%rsp)
               	movl	$0x0, 0x5c(%rsp)
               	movss	0x50(%rsp), %xmm0
               	movss	0x54(%rsp), %xmm1
               	vinsertps	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0],xmm0[2,3]
               	movss	0x58(%rsp), %xmm1
               	vinsertps	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[0],xmm0[3]
               	movss	0x5c(%rsp), %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[0]
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	cvttps2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$0x2fffffffe, %r11      # imm = 0x2FFFFFFFE
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xb3, %eax
               	addq	$0xe8, %rsp
               	retq
               	movl	$0xcf000000, 0x60(%rsp) # imm = 0xCF000000
               	movl	$0x4f000000, 0x64(%rsp) # imm = 0x4F000000
               	movl	$0x0, 0x68(%rsp)
               	movl	$0x0, 0x6c(%rsp)
               	movss	0x60(%rsp), %xmm0
               	movss	0x64(%rsp), %xmm1
               	vinsertps	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0],xmm0[2,3]
               	movss	0x68(%rsp), %xmm1
               	vinsertps	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[0],xmm0[3]
               	movss	0x6c(%rsp), %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[0]
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	cvttps2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x7fffffff80000000, %r11 # imm = 0x8000000080000000
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xb4, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x28(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x28(%rsp), %eax
               	andl	$0xffff9fff, %eax       # imm = 0xFFFF9FFF
               	orl	$0x2000, %eax           # imm = 0x2000
               	movl	%eax, 0x28(%rsp)
               	leaq	0x28(%rsp), %rax
               	ldmxcsr	(%rax)
               	movl	$0x40200000, 0x70(%rsp) # imm = 0x40200000
               	movl	$0xc0200000, 0x74(%rsp) # imm = 0xC0200000
               	movl	$0x0, 0x78(%rsp)
               	movl	$0x0, 0x7c(%rsp)
               	movss	0x70(%rsp), %xmm0
               	movss	0x74(%rsp), %xmm1
               	vinsertps	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0],xmm0[2,3]
               	movss	0x78(%rsp), %xmm1
               	vinsertps	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[0],xmm0[3]
               	movss	0x7c(%rsp), %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[0]
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	cvtps2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x2fffffffe, %r11     # imm = 0xFFFFFFFD00000002
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xb6, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x28(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x28(%rsp), %eax
               	andl	$0xffff9fff, %eax       # imm = 0xFFFF9FFF
               	orl	$0x4000, %eax           # imm = 0x4000
               	movl	%eax, 0x28(%rsp)
               	leaq	0x28(%rsp), %rax
               	ldmxcsr	(%rax)
               	movl	$0x40200000, 0x80(%rsp) # imm = 0x40200000
               	movl	$0xc0200000, 0x84(%rsp) # imm = 0xC0200000
               	movl	$0x0, 0x88(%rsp)
               	movl	$0x0, 0x8c(%rsp)
               	movss	0x80(%rsp), %xmm0
               	movss	0x84(%rsp), %xmm1
               	vinsertps	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0],xmm0[2,3]
               	movss	0x88(%rsp), %xmm1
               	vinsertps	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[0],xmm0[3]
               	movss	0x8c(%rsp), %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[0]
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	cvtps2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x1fffffffd, %r11     # imm = 0xFFFFFFFE00000003
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xb8, %eax
               	addq	$0xe8, %rsp
               	retq
               	movl	$0x3f99999a, 0x90(%rsp) # imm = 0x3F99999A
               	movl	$0xbf99999a, 0x94(%rsp) # imm = 0xBF99999A
               	movl	$0x471c4000, 0x98(%rsp) # imm = 0x471C4000
               	movl	$0xc71c4000, 0x9c(%rsp) # imm = 0xC71C4000
               	movss	0x90(%rsp), %xmm0
               	movss	0x94(%rsp), %xmm1
               	vinsertps	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0],xmm0[2,3]
               	movss	0x98(%rsp), %xmm1
               	vinsertps	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[0],xmm0[3]
               	movss	0x9c(%rsp), %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[0]
               	cvtps2dq	%xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	movl	$0x7fff, %eax           # imm = 0x7FFF
               	cmpl	%eax, %ecx
               	jle	<addr>
               	movq	%rax, %rcx
               	vpinsrw	$0x0, %ecx, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	%eax, %ecx
               	jle	<addr>
               	movq	%rax, %rcx
               	vpinsrw	$0x1, %ecx, %xmm1, %xmm1
               	vpextrd	$0x2, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	%eax, %ecx
               	jle	<addr>
               	movq	%rax, %rcx
               	vpinsrw	$0x2, %ecx, %xmm1, %xmm1
               	vpextrd	$0x3, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	%eax, %ecx
               	jle	<addr>
               	movapd	%xmm1, %xmm0
               	vpinsrw	$0x3, %eax, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x7fff80000000fffe, %r11 # imm = 0x80007FFFFFFF0002
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xb9, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x28(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x28(%rsp), %eax
               	andl	$0xffff9fff, %eax       # imm = 0xFFFF9FFF
               	orl	$0x6000, %eax           # imm = 0x6000
               	movl	%eax, 0x28(%rsp)
               	leaq	0x28(%rsp), %rax
               	ldmxcsr	(%rax)
               	movl	$0x40200000, 0xa0(%rsp) # imm = 0x40200000
               	movl	$0xc0200000, 0xa4(%rsp) # imm = 0xC0200000
               	movl	$0x0, 0xa8(%rsp)
               	movl	$0x0, 0xac(%rsp)
               	movss	0xa0(%rsp), %xmm0
               	movss	0xa4(%rsp), %xmm1
               	vinsertps	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0],xmm0[2,3]
               	movss	0xa8(%rsp), %xmm1
               	vinsertps	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[0],xmm0[3]
               	movss	0xac(%rsp), %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[0]
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	cvtps2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x1fffffffe, %r11     # imm = 0xFFFFFFFE00000002
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xbb, %eax
               	addq	$0xe8, %rsp
               	retq
               	movl	$0x40200000, 0xb0(%rsp) # imm = 0x40200000
               	movl	$0xc0200000, 0xb4(%rsp) # imm = 0xC0200000
               	movl	$0x0, 0xb8(%rsp)
               	movl	$0x0, 0xbc(%rsp)
               	movss	0xb0(%rsp), %xmm0
               	movss	0xb4(%rsp), %xmm1
               	vinsertps	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0],xmm0[2,3]
               	movss	0xb8(%rsp), %xmm1
               	vinsertps	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[0],xmm0[3]
               	movss	0xbc(%rsp), %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[0]
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	cvttps2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x1fffffffe, %r11     # imm = 0xFFFFFFFE00000002
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xbc, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x28(%rsp), %rax
               	stmxcsr	(%rax)
               	andl	$0xffff9fff, 0x28(%rsp) # imm = 0xFFFF9FFF
               	leaq	0x28(%rsp), %rax
               	ldmxcsr	(%rax)
               	movl	$0x3fc00000, 0xc0(%rsp) # imm = 0x3FC00000
               	movl	$0xbfc00000, 0xc4(%rsp) # imm = 0xBFC00000
               	movl	$0x471c4000, 0xc8(%rsp) # imm = 0x471C4000
               	movl	$0x7fc00000, 0xcc(%rsp) # imm = 0x7FC00000
               	movss	0xc0(%rsp), %xmm0
               	movss	0xc4(%rsp), %xmm1
               	vinsertps	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0],xmm0[2,3]
               	movss	0xc8(%rsp), %xmm1
               	vinsertps	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[0],xmm0[3]
               	movss	0xcc(%rsp), %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[0]
               	cvtps2dq	%xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	movl	$0x7fff, %eax           # imm = 0x7FFF
               	cmpl	%eax, %ecx
               	jle	<addr>
               	movq	%rax, %rcx
               	vpinsrw	$0x0, %ecx, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	%eax, %ecx
               	jle	<addr>
               	movq	%rax, %rcx
               	vpinsrw	$0x1, %ecx, %xmm1, %xmm1
               	vpextrd	$0x2, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	%eax, %ecx
               	jle	<addr>
               	movq	%rax, %rcx
               	vpinsrw	$0x2, %ecx, %xmm1, %xmm1
               	vpextrd	$0x3, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	%eax, %ecx
               	jle	<addr>
               	movapd	%xmm1, %xmm0
               	vpinsrw	$0x3, %eax, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x7fff80000001fffe, %r11 # imm = 0x80007FFFFFFE0002
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xbe, %eax
               	addq	$0xe8, %rsp
               	retq
               	movl	$0x43960000, 0xd0(%rsp) # imm = 0x43960000
               	movl	$0xc3960000, 0xd4(%rsp) # imm = 0xC3960000
               	movl	$0x3f000000, 0xd8(%rsp) # imm = 0x3F000000
               	movl	$0xc0e00000, 0xdc(%rsp) # imm = 0xC0E00000
               	movss	0xd0(%rsp), %xmm0
               	movss	0xd4(%rsp), %xmm1
               	vinsertps	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0],xmm0[2,3]
               	movss	0xd8(%rsp), %xmm1
               	vinsertps	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[0],xmm0[3]
               	movss	0xdc(%rsp), %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[0]
               	cvtps2dq	%xmm0, %xmm0
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	movl	$0x7f, %eax
               	cmpl	$0x7f, %ecx
               	jle	<addr>
               	movq	%rax, %rcx
               	vpinsrb	$0x0, %ecx, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	$0x7f, %ecx
               	jle	<addr>
               	movq	%rax, %rcx
               	vpinsrb	$0x1, %ecx, %xmm1, %xmm1
               	vpextrd	$0x2, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	$0x7f, %ecx
               	jle	<addr>
               	movq	%rax, %rcx
               	vpinsrb	$0x2, %ecx, %xmm1, %xmm1
               	vpextrd	$0x3, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	$0x7f, %ecx
               	jle	<addr>
               	movapd	%xmm1, %xmm0
               	vpinsrb	$0x3, %eax, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movl	$0xf900807f, %r11d      # imm = 0xF900807F
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xbf, %eax
               	addq	$0xe8, %rsp
               	retq
               	vpbroadcastd	<rip>, %xmm0 # <addr>
               	movss	<rip>, %xmm1 # <addr>
               	movss	<rip>, %xmm2 # <addr>
               	vpermilps	$0x2, %xmm0, %xmm3 # xmm3 = xmm0[2,0,0,0]
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	movapd	%xmm1, %xmm4
               	ucomiss	%xmm1, %xmm4
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm2, %xmm1
               	ucomiss	%xmm2, %xmm1
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm3, %xmm1
               	ucomiss	<rip>, %xmm1 # <addr>
               	jp	<addr>
               	jne	<addr>
               	ucomiss	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0xc1, %eax
               	addq	$0xe8, %rsp
               	retq
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movss	<rip>, %xmm1 # <addr>
               	movss	<rip>, %xmm2 # <addr>
               	vpermilps	$0x2, %xmm0, %xmm3 # xmm3 = xmm0[2,0,0,0]
               	vpermilps	$0x3, %xmm0, %xmm4 # xmm4 = xmm0[3,0,0,0]
               	movapd	%xmm1, %xmm5
               	ucomiss	%xmm1, %xmm5
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm2, %xmm1
               	ucomiss	%xmm2, %xmm1
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm3, %xmm1
               	movss	<rip>, %xmm2 # <addr>
               	ucomiss	%xmm2, %xmm1
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm4, %xmm1
               	ucomiss	<rip>, %xmm1 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0xc3, %eax
               	addq	$0xe8, %rsp
               	retq
               	movss	<rip>, %xmm3 # <addr>
               	movss	<rip>, %xmm4 # <addr>
               	movss	<rip>, %xmm1 # <addr>
               	xorps	%xmm5, %xmm5
               	movapd	%xmm3, %xmm6
               	ucomiss	%xmm3, %xmm6
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm4, %xmm3
               	ucomiss	%xmm4, %xmm3
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm1, %xmm3
               	ucomiss	%xmm1, %xmm3
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm5, %xmm3
               	ucomiss	%xmm5, %xmm3
               	jp	<addr>
               	je	<addr>
               	movl	$0xc5, %eax
               	addq	$0xe8, %rsp
               	retq
               	movss	<rip>, %xmm3 # <addr>
               	movss	<rip>, %xmm4 # <addr>
               	movss	<rip>, %xmm5 # <addr>
               	xorps	%xmm6, %xmm6
               	movapd	%xmm3, %xmm7
               	ucomiss	%xmm3, %xmm7
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm4, %xmm3
               	ucomiss	%xmm4, %xmm3
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm5, %xmm3
               	ucomiss	%xmm5, %xmm3
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm6, %xmm3
               	ucomiss	%xmm6, %xmm3
               	jp	<addr>
               	je	<addr>
               	movl	$0xc7, %eax
               	addq	$0xe8, %rsp
               	retq
               	movss	<rip>, %xmm3 # <addr>
               	movss	<rip>, %xmm4 # <addr>
               	movss	<rip>, %xmm5 # <addr>
               	movapd	%xmm3, %xmm6
               	ucomiss	%xmm3, %xmm6
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm4, %xmm3
               	ucomiss	%xmm4, %xmm3
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm1, %xmm3
               	ucomiss	%xmm1, %xmm3
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm5, %xmm1
               	ucomiss	%xmm5, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0xc9, %eax
               	addq	$0xe8, %rsp
               	retq
               	movss	<rip>, %xmm1 # <addr>
               	movss	<rip>, %xmm4 # <addr>
               	movss	<rip>, %xmm5 # <addr>
               	movss	<rip>, %xmm3 # <addr>
               	movapd	%xmm1, %xmm6
               	ucomiss	%xmm1, %xmm6
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm4, %xmm1
               	ucomiss	%xmm4, %xmm1
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm5, %xmm1
               	ucomiss	%xmm5, %xmm1
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm3, %xmm1
               	ucomiss	%xmm3, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0xcb, %eax
               	addq	$0xe8, %rsp
               	retq
               	movss	<rip>, %xmm4 # <addr>
               	movss	<rip>, %xmm5 # <addr>
               	movss	<rip>, %xmm1 # <addr>
               	movapd	%xmm4, %xmm6
               	ucomiss	%xmm4, %xmm6
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm5, %xmm6
               	ucomiss	%xmm5, %xmm6
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm2, %xmm6
               	ucomiss	%xmm2, %xmm6
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm1, %xmm6
               	ucomiss	%xmm1, %xmm6
               	jp	<addr>
               	je	<addr>
               	movl	$0xcd, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x10(%rsp), %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	leaq	0x18(%rsp), %rcx
               	incq	%rcx
               	movq	(%rax), %r10
               	movq	%r10, (%rcx)
               	movsd	0x19(%rsp), %xmm1
               	vmovaps	%xmm0, %xmm6
               	vpermilps	$0x1, %xmm0, %xmm7 # xmm7 = xmm0[1,0,0,0]
               	vmovaps	%xmm1, %xmm8
               	vpermilps	$0x1, %xmm1, %xmm9 # xmm9 = xmm1[1,0,0,0]
               	ucomiss	%xmm4, %xmm6
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm7, %xmm4
               	ucomiss	%xmm5, %xmm4
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm8, %xmm4
               	ucomiss	<rip>, %xmm4 # <addr>
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm9, %xmm4
               	ucomiss	<rip>, %xmm4 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0xd2, %eax
               	addq	$0xe8, %rsp
               	retq
               	vmovaps	%xmm1, %xmm4
               	vpermilps	$0x1, %xmm1, %xmm1 # xmm1 = xmm1[1,0,0,0]
               	vpermilps	$0x2, %xmm0, %xmm5 # xmm5 = xmm0[2,0,0,0]
               	vpermilps	$0x3, %xmm0, %xmm6 # xmm6 = xmm0[3,0,0,0]
               	ucomiss	<rip>, %xmm4 # <addr>
               	jp	<addr>
               	jne	<addr>
               	ucomiss	<rip>, %xmm1 # <addr>
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm5, %xmm1
               	ucomiss	%xmm2, %xmm1
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm6, %xmm1
               	ucomiss	<rip>, %xmm1 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0xd4, %eax
               	addq	$0xe8, %rsp
               	retq
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	movsd	%xmm0, 0x19(%rsp)
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0x21(%rsp)
               	leaq	0x8(%rsp), %rax
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movss	0x8(%rsp), %xmm0
               	ucomiss	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	jne	<addr>
               	movss	0xc(%rsp), %xmm0
               	ucomiss	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	jne	<addr>
               	movss	0x10(%rsp), %xmm0
               	ucomiss	%xmm3, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movss	0x14(%rsp), %xmm0
               	ucomiss	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0xd9, %eax
               	addq	$0xe8, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0xe8, %rsp
               	retq
               	movq	$-0x80, %rax
               	cmpl	$-0x80, %ecx
               	cmovgeq	%rcx, %rax
               	jmp	<addr>
               	movq	$-0x80, %rdx
               	cmpl	$-0x80, %ecx
               	cmovlq	%rdx, %rcx
               	jmp	<addr>
               	movq	$-0x80, %rdx
               	cmpl	$-0x80, %ecx
               	cmovlq	%rdx, %rcx
               	jmp	<addr>
               	movq	$-0x80, %rdx
               	cmpl	$-0x80, %ecx
               	cmovlq	%rdx, %rcx
               	jmp	<addr>
               	movq	$-0x8000, %rax          # imm = 0x8000
               	cmpl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	cmovgeq	%rcx, %rax
               	jmp	<addr>
               	movq	$-0x8000, %rdx          # imm = 0x8000
               	cmpl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	cmovlq	%rdx, %rcx
               	jmp	<addr>
               	movq	$-0x8000, %rdx          # imm = 0x8000
               	cmpl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	cmovlq	%rdx, %rcx
               	jmp	<addr>
               	movq	$-0x8000, %rdx          # imm = 0x8000
               	cmpl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	cmovlq	%rdx, %rcx
               	jmp	<addr>
               	movq	$-0x8000, %rax          # imm = 0x8000
               	cmpl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	cmovgeq	%rcx, %rax
               	jmp	<addr>
               	movq	$-0x8000, %rdx          # imm = 0x8000
               	cmpl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	cmovlq	%rdx, %rcx
               	jmp	<addr>
               	movq	$-0x8000, %rdx          # imm = 0x8000
               	cmpl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	cmovlq	%rdx, %rcx
               	jmp	<addr>
               	movq	$-0x8000, %rdx          # imm = 0x8000
               	cmpl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	cmovlq	%rdx, %rcx
               	jmp	<addr>

<ssse3>:
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r10d, %r10d
               	movq	%r10, 0x38(%rsp)
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rax
               	shrq	$0xc, %rax
               	xorq	%rax, %rcx
               	movq	%rcx, %rax
               	shlq	$0x19, %rax
               	xorq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x1b, %rax
               	xorq	%rax, %rcx
               	movabsq	$0x2545f4914f6cdd1d, %rax # imm = 0x2545F4914F6CDD1D
               	movq	%rcx, %r8
               	imulq	%rax, %r8
               	movq	%rcx, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, <rip> # <addr>
               	imulq	%rax, %rcx
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	shrxq	%rdx, %rcx, %rsi
               	testb	$0x3, %sil
               	jne	<addr>
               	movl	$0xff, %esi
               	shlxq	%rdx, %rsi, %rsi
               	andnq	%r8, %rsi, %rsi
               	leaq	<rip>, %r8 # <addr>
               	leaq	0x2(%rdx), %rdi
               	shrxq	%rdi, %rcx, %rdi
               	andq	$0x3, %rdi
               	movzbq	(%r8,%rdi), %rdi
               	shlxq	%rdx, %rdi, %r8
               	orq	%rsi, %r8
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rax
               	shrq	$0xc, %rax
               	xorq	%rax, %rcx
               	movq	%rcx, %rax
               	shlq	$0x19, %rax
               	xorq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x1b, %rax
               	xorq	%rax, %rcx
               	movabsq	$0x2545f4914f6cdd1d, %rax # imm = 0x2545F4914F6CDD1D
               	movq	%rcx, %r9
               	imulq	%rax, %r9
               	movq	%rcx, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, <rip> # <addr>
               	imulq	%rax, %rcx
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	shrxq	%rdx, %rcx, %rsi
               	testb	$0x3, %sil
               	jne	<addr>
               	movl	$0xff, %esi
               	shlxq	%rdx, %rsi, %rsi
               	andnq	%r9, %rsi, %rsi
               	leaq	<rip>, %r9 # <addr>
               	leaq	0x2(%rdx), %rdi
               	shrxq	%rdi, %rcx, %rdi
               	andq	$0x3, %rdi
               	movzbq	(%r9,%rdi), %rdi
               	shlxq	%rdx, %rdi, %r9
               	orq	%rsi, %r9
               	jmp	<addr>
               	xorl	%r13d, %r13d
               	leaq	<rip>, %rax # <addr>
               	movslq	(%rax,%r13,4), %rsi
               	movl	$0x40, %eax
               	cltd
               	idivl	%esi
               	movq	%rax, %r14
               	xorl	%edx, %edx
               	leal	-0x1(%rsi), %eax
               	movslq	%eax, %rbp
               	movl	$0x1, %eax
               	shlxq	%rsi, %rax, %rax
               	decq	%rax
               	movl	$0x1, %ecx
               	shlxq	%rsi, %rcx, %r12
               	movq	%rdx, %r10
               	movq	%rdx, %r11
               	jmp	<addr>
               	andq	%rax, %rcx
               	shlxq	%rbx, %rcx, %rcx
               	orq	%rcx, %r10
               	incl	%edx
               	cmpl	%r14d, %edx
               	jge	<addr>
               	cmpl	$0x40, %esi
               	jne	<addr>
               	movq	%r8, %rcx
               	cmpl	$0x40, %esi
               	jge	<addr>
               	shrxq	%rbp, %rcx, %rdi
               	testq	%rdi, %rdi
               	je	<addr>
               	movl	$0x1, %edi
               	shlxq	%rsi, %rdi, %rdi
               	subq	%rdi, %rcx
               	cmpl	$0x40, %esi
               	jne	<addr>
               	movq	%r9, %rdi
               	cmpl	$0x40, %esi
               	jge	<addr>
               	shrxq	%rbp, %rdi, %rbx
               	testq	%rbx, %rbx
               	je	<addr>
               	movl	$0x1, %ebx
               	shlxq	%rsi, %rbx, %rbx
               	subq	%rbx, %rdi
               	movq	%rcx, %rbx
               	negq	%rbx
               	testq	%rcx, %rcx
               	cmovgeq	%rcx, %rbx
               	movq	%rbx, %r15
               	andq	%rax, %r15
               	movl	%esi, %ebx
               	imull	%edx, %ebx
               	movslq	%ebx, %rbx
               	shlxq	%rbx, %r15, %r15
               	orq	%r15, %r11
               	testq	%rdi, %rdi
               	jge	<addr>
               	negq	%rcx
               	jmp	<addr>
               	xorl	%r15d, %r15d
               	testq	%rdi, %rdi
               	cmoveq	%r15, %rcx
               	jmp	<addr>
               	movl	%esi, %edi
               	imull	%edx, %edi
               	movslq	%edi, %rdi
               	shrxq	%rdi, %r9, %rdi
               	leaq	-0x1(%r12), %rbx
               	andq	%rbx, %rdi
               	jmp	<addr>
               	movl	%esi, %ecx
               	imull	%edx, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %r8, %rcx
               	movl	$0x1, %edi
               	shlxq	%rsi, %rdi, %rdi
               	decq	%rdi
               	andq	%rdi, %rcx
               	jmp	<addr>
               	nopl	(%rax)
               	cmpl	$0x8, %esi
               	jne	<addr>
               	vmovq	%r8, %xmm2
               	pabsb	%xmm2, %xmm2
               	vmovq	%xmm2, %rax
               	cmpl	$0x8, %esi
               	jne	<addr>
               	vmovq	%r8, %xmm2
               	vmovq	%r9, %xmm3
               	vpsignb	%xmm3, %xmm2, %xmm2
               	vmovq	%xmm2, %rcx
               	cmpq	%r11, %rax
               	jne	<addr>
               	nopw	(%rax,%rax)
               	cmpq	%r10, %rcx
               	je	<addr>
               	jmp	<addr>
               	cmpl	$0x10, %esi
               	jne	<addr>
               	vmovq	%r8, %xmm2
               	vmovq	%r9, %xmm3
               	vpsignw	%xmm3, %xmm2, %xmm2
               	vmovq	%xmm2, %rcx
               	jmp	<addr>
               	vmovq	%r8, %xmm2
               	vmovq	%r9, %xmm3
               	vpsignd	%xmm3, %xmm2, %xmm2
               	vmovq	%xmm2, %rcx
               	jmp	<addr>
               	nop
               	cmpl	$0x10, %esi
               	jne	<addr>
               	vmovq	%r8, %xmm2
               	pabsw	%xmm2, %xmm2
               	vmovq	%xmm2, %rax
               	jmp	<addr>
               	vmovq	%r8, %xmm2
               	pabsd	%xmm2, %xmm2
               	vmovq	%xmm2, %rax
               	jmp	<addr>
               	incq	%r13
               	cmpl	$0x3, %r13d
               	jl	<addr>
               	xorl	%esi, %esi
               	movq	%r8, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movq	%rax, %rcx
               	shrq	$0xf, %rcx
               	leaq	-0x10000(%rax), %rdx
               	testq	%rcx, %rcx
               	cmoveq	%rax, %rdx
               	movq	%r8, %rax
               	shrq	$0x10, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movq	%rax, %rcx
               	shrq	$0xf, %rcx
               	leaq	-0x10000(%rax), %rbp
               	testq	%rcx, %rcx
               	cmoveq	%rax, %rbp
               	movq	%r9, %r10
               	andq	$0xffff, %r10           # imm = 0xFFFF
               	movq	%r10, %rax
               	shrq	$0xf, %rax
               	leaq	-0x10000(%r10), %rcx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r10
               	movq	%r9, %rax
               	shrq	$0x10, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movq	%rax, %rcx
               	shrq	$0xf, %rcx
               	leaq	-0x10000(%rax), %r11
               	testq	%rcx, %rcx
               	cmoveq	%rax, %r11
               	leaq	(%rdx,%rbp), %rax
               	movq	%rax, %rdi
               	andq	$0xffff, %rdi           # imm = 0xFFFF
               	orq	%rsi, %rdi
               	leal	(%r10,%r11), %ecx
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movl	$0x7fff, %ecx           # imm = 0x7FFF
               	cmpl	%ecx, %eax
               	jle	<addr>
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	orq	%rsi, %rcx
               	leaq	(%r10,%r11), %rbx
               	movl	$0x7fff, %eax           # imm = 0x7FFF
               	cmpl	%eax, %ebx
               	jle	<addr>
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	shlq	$0x20, %rax
               	orq	%rcx, %rax
               	movl	%edx, %ebx
               	subl	%ebp, %ebx
               	andq	$0xffff, %rbx           # imm = 0xFFFF
               	orq	%rsi, %rbx
               	movl	%r10d, %ecx
               	subl	%r11d, %ecx
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	shlq	$0x20, %rcx
               	orq	%rcx, %rbx
               	movq	%rdx, %rcx
               	subq	%rbp, %rcx
               	movl	$0x7fff, %edx           # imm = 0x7FFF
               	cmpl	%edx, %ecx
               	jle	<addr>
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	orq	%rsi, %rdx
               	movq	%r10, %rsi
               	subq	%r11, %rsi
               	movl	$0x7fff, %ecx           # imm = 0x7FFF
               	cmpl	%ecx, %esi
               	jle	<addr>
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	shlq	$0x20, %rcx
               	orq	%rdx, %rcx
               	movq	%r8, %rdx
               	shrq	$0x20, %rdx
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	movq	%rdx, %rsi
               	shrq	$0xf, %rsi
               	leaq	-0x10000(%rdx), %r10
               	testq	%rsi, %rsi
               	cmoveq	%rdx, %r10
               	movq	%r8, %r11
               	shrq	$0x30, %r11
               	movq	%r11, %rdx
               	shrq	$0xf, %rdx
               	leaq	-0x10000(%r11), %rsi
               	testq	%rdx, %rdx
               	cmovneq	%rsi, %r11
               	movq	%r9, %rdx
               	shrq	$0x20, %rdx
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	movq	%rdx, %rsi
               	shrq	$0xf, %rsi
               	leaq	-0x10000(%rdx), %rbp
               	testq	%rsi, %rsi
               	cmoveq	%rdx, %rbp
               	movq	%r9, %r14
               	shrq	$0x30, %r14
               	movq	%r14, %rdx
               	shrq	$0xf, %rdx
               	leaq	-0x10000(%r14), %rsi
               	testq	%rdx, %rdx
               	cmovneq	%rsi, %r14
               	leal	(%r10,%r11), %edx
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rdi
               	leal	(%rbp,%r14), %edx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rdi
               	leaq	(%r10,%r11), %rsi
               	movl	$0x7fff, %edx           # imm = 0x7FFF
               	cmpl	%edx, %esi
               	jle	<addr>
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	shlq	$0x10, %rdx
               	orq	%rax, %rdx
               	leaq	(%rbp,%r14), %rax
               	movl	$0x7fff, %esi           # imm = 0x7FFF
               	cmpl	%esi, %eax
               	jle	<addr>
               	shlq	$0x30, %rsi
               	orq	%rdx, %rsi
               	movl	%r10d, %edx
               	subl	%r11d, %edx
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	shlq	$0x10, %rdx
               	orq	%rbx, %rdx
               	movl	%ebp, %eax
               	subl	%r14d, %eax
               	shlq	$0x30, %rax
               	orq	%rax, %rdx
               	subq	%r11, %r10
               	movl	$0x7fff, %eax           # imm = 0x7FFF
               	cmpl	%eax, %r10d
               	jle	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	shlq	$0x10, %rax
               	orq	%rcx, %rax
               	movq	%rbp, %r10
               	subq	%r14, %r10
               	movl	$0x7fff, %ecx           # imm = 0x7FFF
               	cmpl	%ecx, %r10d
               	jle	<addr>
               	shlq	$0x30, %rcx
               	orq	%rax, %rcx
               	vmovq	%r8, %xmm2
               	vpinsrq	$0x1, %r9, %xmm2, %xmm2
               	vphaddw	%xmm2, %xmm2, %xmm2
               	vmovq	%xmm2, %rax
               	cmpq	%rdi, %rax
               	jne	<addr>
               	vmovq	%r8, %xmm2
               	vpinsrq	$0x1, %r9, %xmm2, %xmm2
               	vphaddsw	%xmm2, %xmm2, %xmm2
               	vmovq	%xmm2, %rax
               	cmpq	%rsi, %rax
               	jne	<addr>
               	vmovq	%r8, %xmm2
               	vpinsrq	$0x1, %r9, %xmm2, %xmm2
               	vphsubw	%xmm2, %xmm2, %xmm2
               	vmovq	%xmm2, %rax
               	cmpq	%rdx, %rax
               	jne	<addr>
               	vmovq	%r8, %xmm2
               	vpinsrq	$0x1, %r9, %xmm2, %xmm2
               	vphsubsw	%xmm2, %xmm2, %xmm2
               	vmovq	%xmm2, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movl	%r8d, %eax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movq	%r8, %rcx
               	shrq	$0x20, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1f, %rsi
               	addl	%ecx, %eax
               	movl	%eax, %r11d
               	movl	%r9d, %eax
               	movq	%rax, %rdi
               	shrq	$0x1f, %rdi
               	movq	%r9, %rcx
               	shrq	$0x20, %rcx
               	movq	%rcx, %r10
               	shrq	$0x1f, %r10
               	leal	(%rax,%rcx), %edx
               	shlq	$0x20, %rdx
               	orq	%rdx, %r11
               	vmovq	%r8, %xmm2
               	vpinsrq	$0x1, %r9, %xmm2, %xmm2
               	vphaddd	%xmm2, %xmm2, %xmm2
               	vmovq	%xmm2, %rdx
               	nopl	(%rax)
               	cmpq	%r11, %rdx
               	jne	<addr>
               	movl	%r8d, %edx
               	movq	%rdx, %r11
               	shrq	$0x1f, %r11
               	movq	%r8, %r11
               	shrq	$0x20, %r11
               	subl	%r11d, %edx
               	subl	%ecx, %eax
               	shlq	$0x20, %rax
               	orq	%rax, %rdx
               	vmovq	%r8, %xmm2
               	vpinsrq	$0x1, %r9, %xmm2, %xmm2
               	vphsubd	%xmm2, %xmm2, %xmm2
               	vmovq	%xmm2, %rax
               	nopl	(%rax,%rax)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movq	%r8, %rdx
               	andq	$0xff, %rdx
               	movq	%r9, %rax
               	andq	$0xff, %rax
               	movq	%rax, %rcx
               	shrq	$0x7, %rcx
               	leaq	-0x100(%rax), %rsi
               	testq	%rcx, %rcx
               	cmovneq	%rsi, %rax
               	imulq	%rax, %rdx
               	movq	%r8, %rcx
               	shrq	$0x8, %rcx
               	andq	$0xff, %rcx
               	movq	%r9, %rax
               	shrq	$0x8, %rax
               	andq	$0xff, %rax
               	movq	%rax, %rsi
               	shrq	$0x7, %rsi
               	leaq	-0x100(%rax), %rdi
               	testq	%rsi, %rsi
               	cmovneq	%rdi, %rax
               	imulq	%rax, %rcx
               	addq	%rcx, %rdx
               	movl	$0x7fff, %eax           # imm = 0x7FFF
               	cmpl	%eax, %edx
               	jle	<addr>
               	movq	%rax, %rdx
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	movq	%r8, %rsi
               	shrq	$0x10, %rsi
               	andq	$0xff, %rsi
               	movq	%r9, %rcx
               	shrq	$0x10, %rcx
               	andq	$0xff, %rcx
               	movq	%rcx, %rdi
               	shrq	$0x7, %rdi
               	leaq	-0x100(%rcx), %r10
               	testq	%rdi, %rdi
               	cmovneq	%r10, %rcx
               	imulq	%rcx, %rsi
               	movq	%r8, %rdi
               	shrq	$0x18, %rdi
               	andq	$0xff, %rdi
               	movq	%r9, %rcx
               	shrq	$0x18, %rcx
               	andq	$0xff, %rcx
               	movq	%rcx, %r10
               	shrq	$0x7, %r10
               	leaq	-0x100(%rcx), %r11
               	testq	%r10, %r10
               	cmovneq	%r11, %rcx
               	imulq	%rcx, %rdi
               	leaq	(%rsi,%rdi), %rcx
               	cmpl	%eax, %ecx
               	jle	<addr>
               	movq	%rax, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	shlq	$0x10, %rcx
               	orq	%rdx, %rcx
               	movq	%r8, %rsi
               	shrq	$0x20, %rsi
               	andq	$0xff, %rsi
               	movq	%r9, %rdx
               	shrq	$0x20, %rdx
               	andq	$0xff, %rdx
               	movq	%rdx, %rdi
               	shrq	$0x7, %rdi
               	leaq	-0x100(%rdx), %r10
               	testq	%rdi, %rdi
               	cmovneq	%r10, %rdx
               	imulq	%rdx, %rsi
               	movq	%r8, %rdi
               	shrq	$0x28, %rdi
               	andq	$0xff, %rdi
               	movq	%r9, %rdx
               	shrq	$0x28, %rdx
               	andq	$0xff, %rdx
               	movq	%rdx, %r10
               	shrq	$0x7, %r10
               	leaq	-0x100(%rdx), %r11
               	testq	%r10, %r10
               	cmovneq	%r11, %rdx
               	imulq	%rdx, %rdi
               	leaq	(%rsi,%rdi), %rdx
               	cmpl	%eax, %edx
               	jle	<addr>
               	movq	%rax, %rdx
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	shlq	$0x20, %rdx
               	orq	%rcx, %rdx
               	movq	%r8, %rsi
               	shrq	$0x30, %rsi
               	andq	$0xff, %rsi
               	movq	%r9, %rcx
               	shrq	$0x30, %rcx
               	andq	$0xff, %rcx
               	movq	%rcx, %rdi
               	shrq	$0x7, %rdi
               	leaq	-0x100(%rcx), %r10
               	testq	%rdi, %rdi
               	cmovneq	%r10, %rcx
               	imulq	%rcx, %rsi
               	movq	%r8, %rdi
               	shrq	$0x38, %rdi
               	movq	%r9, %rcx
               	shrq	$0x38, %rcx
               	movq	%rcx, %r10
               	shrq	$0x7, %r10
               	leaq	-0x100(%rcx), %r11
               	testq	%r10, %r10
               	cmovneq	%r11, %rcx
               	imulq	%rcx, %rdi
               	leaq	(%rsi,%rdi), %rcx
               	cmpl	%eax, %ecx
               	jle	<addr>
               	shlq	$0x30, %rax
               	orq	%rdx, %rax
               	vmovq	%r8, %xmm2
               	vmovq	%r9, %xmm3
               	vpmaddubsw	%xmm3, %xmm2, %xmm2
               	vmovq	%xmm2, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	xorl	%ecx, %ecx
               	vpinsrd	$0x0, %ecx, %xmm0, %xmm0
               	jmp	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	shll	$0x4, %eax
               	movslq	%eax, %rsi
               	shrxq	%rsi, %r8, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movq	%rax, %rdx
               	shrq	$0xf, %rdx
               	leaq	-0x10000(%rax), %rdi
               	testq	%rdx, %rdx
               	movq	%rax, %rdx
               	cmovneq	%rdi, %rdx
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	shll	$0x4, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %r9, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movq	%rax, %rdi
               	shrq	$0xf, %rdi
               	leaq	-0x10000(%rax), %r10
               	testq	%rdi, %rdi
               	cmovneq	%r10, %rax
               	imulq	%rax, %rdx
               	sarq	$0xe, %rdx
               	leaq	0x1(%rdx), %rax
               	sarq	%rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	shlxq	%rsi, %rax, %rax
               	orq	%rax, %rcx
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	incl	%eax
               	vpinsrd	$0x0, %eax, %xmm0, %xmm0
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x4, %rax
               	jl	<addr>
               	xorl	%edx, %edx
               	vmovq	%r8, %xmm2
               	vmovq	%r9, %xmm3
               	vpmulhrsw	%xmm3, %xmm2, %xmm2
               	vmovq	%xmm2, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpinsrd	$0x0, %edx, %xmm1, %xmm1
               	movq	%rdx, %rcx
               	jmp	<addr>
               	shlxq	%rsi, %rax, %rax
               	orq	%rax, %rcx
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	incl	%eax
               	vpinsrd	$0x0, %eax, %xmm1, %xmm1
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	cmpq	$0x8, %rax
               	jge	<addr>
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	shll	$0x3, %eax
               	movslq	%eax, %rsi
               	shrxq	%rsi, %r9, %rax
               	andl	$0xff, %eax
               	testb	$-0x80, %al
               	je	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	shll	$0x3, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %r9, %rax
               	andl	$0xff, %eax
               	andq	$0x7, %rax
               	shlq	$0x3, %rax
               	shrxq	%rax, %r8, %rax
               	andq	$0xff, %rax
               	jmp	<addr>
               	xorl	%eax, %eax
               	vmovq	%r9, %xmm2
               	vpand	<rip>, %xmm2, %xmm2 # <addr>
               	vmovq	%r8, %xmm3
               	vpshufb	%xmm2, %xmm3, %xmm2
               	vmovq	%xmm2, %rdx
               	cmpq	%rcx, %rdx
               	jne	<addr>
               	vmovq	%r9, %xmm2
               	vpinsrq	$0x1, %r8, %xmm2, %xmm2
               	psrldq	$0x0, %xmm2             # xmm2 = xmm2[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovq	%xmm2, %rsi
               	movq	%r9, %rcx
               	andq	$0xff, %rcx
               	movq	%r9, %rdx
               	shrq	$0x8, %rdx
               	andq	$0xff, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movq	%r9, %rdx
               	shrq	$0x10, %rdx
               	andq	$0xff, %rdx
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	movq	%r9, %rdx
               	shrq	$0x18, %rdx
               	andq	$0xff, %rdx
               	shlq	$0x18, %rdx
               	orq	%rdx, %rcx
               	movq	%r9, %rdx
               	shrq	$0x20, %rdx
               	andl	$0xff, %edx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%r9, %rdx
               	shrq	$0x28, %rdx
               	andl	$0xff, %edx
               	shlq	$0x28, %rdx
               	orq	%rdx, %rcx
               	movq	%r9, %rdx
               	shrq	$0x30, %rdx
               	andl	$0xff, %edx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	movq	%r9, %rdx
               	shrq	$0x38, %rdx
               	shlq	$0x38, %rdx
               	orq	%rdx, %rcx
               	cmpq	%rcx, %rsi
               	jne	<addr>
               	vmovq	%r9, %xmm2
               	vpinsrq	$0x1, %r8, %xmm2, %xmm2
               	psrldq	$0x1, %xmm2             # xmm2 = xmm2[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero
               	vmovq	%xmm2, %r10
               	movq	%r8, %rdi
               	andq	$0xff, %rdi
               	movq	%rax, %rsi
               	jmp	<addr>
               	shlq	$0x3, %rax
               	shlxq	%rax, %rdx, %rax
               	orq	%rax, %rsi
               	movq	%rcx, %rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	leaq	0x1(%rax), %rcx
               	cmpl	$0x8, %ecx
               	jge	<addr>
               	movq	%rcx, %rdx
               	shlq	$0x3, %rdx
               	shrxq	%rdx, %r9, %rdx
               	andq	$0xff, %rdx
               	jmp	<addr>
               	movq	%rdi, %rdx
               	jmp	<addr>
               	cmpq	%rsi, %r10
               	jne	<addr>
               	vmovq	%r9, %xmm2
               	vpinsrq	$0x1, %r8, %xmm2, %xmm2
               	psrldq	$0x5, %xmm2             # xmm2 = xmm2[5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero
               	vmovq	%xmm2, %rdi
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	jmp	<addr>
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shlxq	%rsi, %rcx, %rcx
               	orq	%rcx, %rdx
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	leaq	0x5(%rax), %rcx
               	cmpl	$0x8, %ecx
               	jge	<addr>
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %r9, %rcx
               	andq	$0xff, %rcx
               	jmp	<addr>
               	leaq	-0x3(%rax), %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %r8, %rcx
               	andq	$0xff, %rcx
               	jmp	<addr>
               	nopl	(%rax,%rax)
               	cmpq	%rdx, %rdi
               	jne	<addr>
               	vmovq	%r9, %xmm2
               	vpinsrq	$0x1, %r8, %xmm2, %xmm2
               	psrldq	$0x8, %xmm2             # xmm2 = xmm2[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm2, %rdx
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	movq	%r8, %rcx
               	shrq	$0x8, %rcx
               	andq	$0xff, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	%r8, %rcx
               	shrq	$0x10, %rcx
               	andq	$0xff, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movq	%r8, %rcx
               	shrq	$0x18, %rcx
               	andq	$0xff, %rcx
               	shlq	$0x18, %rcx
               	orq	%rcx, %rax
               	movq	%r8, %rcx
               	shrq	$0x20, %rcx
               	andl	$0xff, %ecx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rax
               	movq	%r8, %rcx
               	shrq	$0x28, %rcx
               	andl	$0xff, %ecx
               	shlq	$0x28, %rcx
               	orq	%rcx, %rax
               	movq	%r8, %rcx
               	shrq	$0x30, %rcx
               	andl	$0xff, %ecx
               	shlq	$0x30, %rcx
               	orq	%rcx, %rax
               	movq	%r8, %rdi
               	shrq	$0x38, %rdi
               	movq	%rdi, %rcx
               	shlq	$0x38, %rcx
               	orq	%rcx, %rax
               	cmpq	%rax, %rdx
               	jne	<addr>
               	vmovq	%r9, %xmm2
               	vpinsrq	$0x1, %r8, %xmm2, %xmm2
               	psrldq	$0x9, %xmm2             # xmm2 = xmm2[9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm2, %r11
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rsi
               	jmp	<addr>
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	shlxq	%r10, %rdx, %rdx
               	orq	%rdx, %rsi
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	leal	0x9(%rax), %edx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	leaq	0x1(%rax), %rdx
               	shlq	$0x3, %rdx
               	shrxq	%rdx, %r8, %rdx
               	andq	$0xff, %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	cmpq	%rsi, %r11
               	jne	<addr>
               	vmovq	%r9, %xmm2
               	vpinsrq	$0x1, %r8, %xmm2, %xmm2
               	psrldq	$0xf, %xmm2             # xmm2 = xmm2[15],zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm2, %r11
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rdx
               	leal	0xf(%rax), %esi
               	cmpl	$0x10, %esi
               	movq	%rcx, %rsi
               	cmovlq	%rdi, %rsi
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	shlxq	%r10, %rsi, %rsi
               	orq	%rsi, %rdx
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	nop
               	cmpq	%rdx, %r11
               	jne	<addr>
               	vmovq	%r9, %xmm2
               	vpinsrq	$0x1, %r8, %xmm2, %xmm2
               	psrldq	$0x10, %xmm2            # xmm2 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm2, %rax
               	nop
               	testq	%rax, %rax
               	jne	<addr>
               	vmovq	%r9, %xmm2
               	vpinsrq	$0x1, %r8, %xmm2, %xmm2
               	psrldq	$0x14, %xmm2            # xmm2 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm2, %rax
               	nop
               	testq	%rax, %rax
               	je	<addr>
               	jmp	<addr>
               	movq	$-0x8000, %rax          # imm = 0x8000
               	cmpl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	cmovgeq	%rcx, %rax
               	jmp	<addr>
               	movq	$-0x8000, %rsi          # imm = 0x8000
               	cmpl	$0xffff8000, %edx       # imm = 0xFFFF8000
               	cmovlq	%rsi, %rdx
               	jmp	<addr>
               	movq	$-0x8000, %rsi          # imm = 0x8000
               	cmpl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	cmovlq	%rsi, %rcx
               	jmp	<addr>
               	movq	$-0x8000, %rcx          # imm = 0x8000
               	cmpl	$0xffff8000, %edx       # imm = 0xFFFF8000
               	cmovlq	%rcx, %rdx
               	jmp	<addr>
               	movq	$-0x8000, %rcx          # imm = 0x8000
               	cmpl	$0xffff8000, %r10d      # imm = 0xFFFF8000
               	cmovgeq	%r10, %rcx
               	jmp	<addr>
               	movq	$-0x8000, %rax          # imm = 0x8000
               	cmpl	$0xffff8000, %r10d      # imm = 0xFFFF8000
               	cmovgeq	%r10, %rax
               	jmp	<addr>
               	movq	$-0x8000, %rsi          # imm = 0x8000
               	cmpl	$0xffff8000, %eax       # imm = 0xFFFF8000
               	cmovgeq	%rax, %rsi
               	jmp	<addr>
               	movq	$-0x8000, %rdx          # imm = 0x8000
               	cmpl	$0xffff8000, %esi       # imm = 0xFFFF8000
               	cmovgeq	%rsi, %rdx
               	jmp	<addr>
               	movq	$-0x8000, %rcx          # imm = 0x8000
               	cmpl	$0xffff8000, %esi       # imm = 0xFFFF8000
               	cmovgeq	%rsi, %rcx
               	jmp	<addr>
               	movq	$-0x8000, %rdx          # imm = 0x8000
               	cmpl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	cmovgeq	%rcx, %rdx
               	jmp	<addr>
               	movq	$-0x8000, %rax          # imm = 0x8000
               	cmpl	$0xffff8000, %ebx       # imm = 0xFFFF8000
               	cmovgeq	%rbx, %rax
               	jmp	<addr>
               	movq	$-0x8000, %rcx          # imm = 0x8000
               	cmpl	$0xffff8000, %eax       # imm = 0xFFFF8000
               	cmovgeq	%rax, %rcx
               	jmp	<addr>
               	addl	$0x1, 0x38(%rsp)
               	movq	0x38(%rsp), %rax
               	cmpl	$0x7d0, %eax            # imm = 0x7D0
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x139, %eax            # imm = 0x139
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x138, %eax            # imm = 0x138
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x137, %eax            # imm = 0x137
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x136, %eax            # imm = 0x136
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x135, %eax            # imm = 0x135
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x134, %eax            # imm = 0x134
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x133, %eax            # imm = 0x133
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x132, %eax            # imm = 0x132
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x130, %eax            # imm = 0x130
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x12b, %eax            # imm = 0x12B
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x127, %eax            # imm = 0x127
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x120, %eax            # imm = 0x120
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x11d, %eax            # imm = 0x11D
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x11a, %eax            # imm = 0x11A
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x119, %eax            # imm = 0x119
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x10e, %eax            # imm = 0x10E
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x78, %rsp
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movsd	<rip>, %xmm2 # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r10 # imm = 0x2545F4914F6CDD1D
               	leaq	<rip>, %r9 # <addr>
               	xorl	%r11d, %r11d
               	movq	<rip>, %rdx # <addr>
               	movq	%rdx, %rax
               	shrq	$0xc, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, %rax
               	shlq	$0x19, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x1b, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, %rcx
               	imulq	%r10, %rcx
               	movq	%rdx, %rax
               	shrq	$0xc, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, %rax
               	shlq	$0x19, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x1b, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, <rip> # <addr>
               	imulq	%r10, %rdx
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rdx, %rdi
               	testb	$0x3, %dil
               	jne	<addr>
               	movl	$0xff, %edi
               	shlxq	%rsi, %rdi, %rdi
               	andnq	%rcx, %rdi, %rdi
               	leaq	0x2(%rsi), %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andq	$0x3, %rcx
               	movzbq	(%r9,%rcx), %rcx
               	shlxq	%rsi, %rcx, %rcx
               	orq	%rdi, %rcx
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shrq	$0xc, %rax
               	xorq	%rax, %rsi
               	movq	%rsi, %rax
               	shlq	$0x19, %rax
               	xorq	%rax, %rsi
               	movq	%rsi, %rax
               	shrq	$0x1b, %rax
               	xorq	%rax, %rsi
               	movq	%rsi, %rdx
               	imulq	%r10, %rdx
               	movq	%rsi, %rax
               	shrq	$0xc, %rax
               	xorq	%rax, %rsi
               	movq	%rsi, %rax
               	shlq	$0x19, %rax
               	xorq	%rax, %rsi
               	movq	%rsi, %rax
               	shrq	$0x1b, %rax
               	xorq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	imulq	%r10, %rsi
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	shrxq	%rdi, %rsi, %r8
               	testb	$0x3, %r8b
               	jne	<addr>
               	movl	$0xff, %r8d
               	shlxq	%rdi, %r8, %r8
               	andnq	%rdx, %r8, %r8
               	leaq	0x2(%rdi), %rdx
               	shrxq	%rdx, %rsi, %rdx
               	andq	$0x3, %rdx
               	movzbq	(%r9,%rdx), %rdx
               	shlxq	%rdi, %rdx, %rdx
               	orq	%r8, %rdx
               	jmp	<addr>
               	movq	%rcx, %xmm0
               	movq	%rdx, %xmm1
               	vpmuludq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rsi
               	movl	%ecx, %eax
               	movl	%edx, %ecx
               	imulq	%rcx, %rax
               	cmpq	%rax, %rsi
               	jne	<addr>
               	incl	%r11d
               	nopw	(%rax,%rax)
               	cmpl	$0x7d0, %r11d           # imm = 0x7D0
               	jl	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	movsd	%xmm0, 0x10(%rsp)
               	movsd	%xmm1, 0x18(%rsp)
               	movsd	0x10(%rsp), %xmm0
               	movsd	0x18(%rsp), %xmm1
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	cvtpd2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x3fffffffe, %r11     # imm = 0xFFFFFFFC00000002
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xef, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	callq	<addr>
               	addq	$0x78, %rsp
               	retq
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	movsd	%xmm0, 0x20(%rsp)
               	movsd	%xmm1, 0x28(%rsp)
               	movsd	0x20(%rsp), %xmm0
               	movsd	0x28(%rsp), %xmm1
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	cvtpd2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x7fffffff80000001, %r11 # imm = 0x800000007FFFFFFF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xf0, %eax
               	jmp	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0x30(%rsp)
               	movsd	%xmm2, 0x38(%rsp)
               	movsd	0x30(%rsp), %xmm0
               	movsd	0x38(%rsp), %xmm1
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	cvtpd2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x7fffffff80000000, %r11 # imm = 0x8000000080000000
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xf1, %eax
               	jmp	<addr>
               	leaq	0x8(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x8(%rsp), %eax
               	andl	$0xffff9fff, %eax       # imm = 0xFFFF9FFF
               	orl	$0x2000, %eax           # imm = 0x2000
               	movl	%eax, 0x8(%rsp)
               	leaq	0x8(%rsp), %rax
               	ldmxcsr	(%rax)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	movsd	%xmm0, 0x40(%rsp)
               	movsd	%xmm1, 0x48(%rsp)
               	movsd	0x40(%rsp), %xmm0
               	movsd	0x48(%rsp), %xmm1
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	cvtpd2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x2fffffffe, %r11     # imm = 0xFFFFFFFD00000002
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xf3, %eax
               	jmp	<addr>
               	leaq	0x8(%rsp), %rax
               	stmxcsr	(%rax)
               	andl	$0xffff9fff, 0x8(%rsp)  # imm = 0xFFFF9FFF
               	leaq	0x8(%rsp), %rax
               	ldmxcsr	(%rax)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	movsd	%xmm0, 0x50(%rsp)
               	movsd	%xmm1, 0x58(%rsp)
               	movsd	0x50(%rsp), %xmm0
               	movsd	0x58(%rsp), %xmm1
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	cvttpd2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$0x7ffffffffffffffe, %r11 # imm = 0x7FFFFFFFFFFFFFFE
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xf5, %eax
               	jmp	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0x60(%rsp)
               	movsd	%xmm2, 0x68(%rsp)
               	movsd	0x60(%rsp), %xmm0
               	movsd	0x68(%rsp), %xmm1
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	cvttpd2dq	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x7fffffff80000000, %r11 # imm = 0x8000000080000000
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xf6, %eax
               	jmp	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	movapd	%xmm0, %xmm2
               	ucomisd	%xmm0, %xmm2
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm1, %xmm0
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xf8, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0xec, %eax
               	jmp	<addr>
